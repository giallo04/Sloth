// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-60: `use "percorso.sloth";` (include piatto di file utente).
//!
//! L'espansione e' testuale e avviene prima del parsing: ogni `use "file";` di primo livello
//! viene sostituito dal testo del file (ricorsivamente). Il resto della pipeline vede quindi un
//! unico sorgente. Una mappa di segmenti `intervallo espanso -> (file, offset originale)` permette
//! di riportare ogni diagnostico al file e alla posizione corretti ([`Expansion::remap`]).
//!
//! Regole: percorsi relativi al file che contiene lo `use`; un file e' incluso una sola volta;
//! le librerie possono contenere solo `fn`, `const` e `use` (piu' il pragma `sloth X.Y;`).

use sloth_diag::{Diagnostic, Edit, Severity, SourceFile, Span as DiagSpan};
use sloth_lower::units::FileDialect;
use sloth_syntax::ast::{ItemKind, Module, UseSource, UseTarget};
use sloth_syntax::{normalize_source, parse};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Profondita' massima di `use` annidati.
const MAX_DEPTH: usize = 32;

#[derive(Debug, Clone)]
struct Segment {
    /// Intervallo `[start, end)` nel testo espanso.
    start: usize,
    end: usize,
    /// Indice in `Expansion::files` (0 = file principale).
    file: usize,
    /// Offset corrispondente a `start` nel testo originale di quel file.
    orig: usize,
}

/// Esito dell'espansione degli `use "file"`.
pub struct Expansion {
    /// Sorgente espanso, da dare al parser.
    pub text: String,
    /// Errori dell'espansione (E3410..E3413), gia' nelle coordinate del file che li contiene.
    pub diagnostics: Vec<Diagnostic>,
    files: Vec<SourceFile>,
    segments: Vec<Segment>,
}

impl Expansion {
    fn identity(normalized: &str) -> Self {
        Expansion {
            text: normalized.to_string(),
            diagnostics: Vec::new(),
            files: Vec::new(),
            segments: Vec::new(),
        }
    }

    /// Dialetto del file da cui viene l'offset `off` del testo espanso.
    /// `main` è il modulo ottenuto dal testo espanso (porta l'intestazione del file principale).
    /// Il secondo valore dice se almeno un file è `sloth 2.0;`.
    pub fn dialects(&self, main: &Module) -> (impl Fn(usize) -> FileDialect + use<'_>, bool) {
        let mut all: Vec<FileDialect> = self
            .files
            .iter()
            .enumerate()
            .map(|(id, f)| dialect_of(id, &parse(f).module))
            .collect();
        if all.is_empty() {
            all.push(dialect_of(0, main));
        }
        let any = all.iter().any(|d| d.implicit);
        (move |off| all[self.locate(off).map_or(0, |s| s.file)], any)
    }

    /// Riga (nel file originale) dell'offset `off` del testo espanso.
    pub fn line_of(&self, off: usize) -> u32 {
        match self.locate(off) {
            Some(s) => {
                let orig = s.orig + off.clamp(s.start, s.end) - s.start;
                self.files[s.file].pos(orig as u32).line
            }
            None => SourceFile::new("", self.text.as_str()).pos(off as u32).line,
        }
    }

    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
    }

    /// Riporta i diagnostici della pipeline (calcolati sul testo espanso) al file e alla
    /// posizione originali: span, etichette e modifiche dei fix.
    pub fn remap(&self, mut diags: Vec<Diagnostic>) -> Vec<Diagnostic> {
        if self.segments.is_empty() {
            return diags;
        }
        let main = self.files[0].name.clone();
        for d in &mut diags {
            self.remap_span(&mut d.span, &main);
            for l in &mut d.labels {
                self.remap_span(&mut l.span, &main);
            }
            for f in &mut d.fixes {
                for e in &mut f.edits {
                    self.remap_edit(e, &main);
                }
            }
        }
        diags
    }

    fn locate(&self, off: usize) -> Option<&Segment> {
        let mut best = None;
        for s in &self.segments {
            if s.start > off {
                break;
            }
            best = Some(s);
            if off < s.end {
                return Some(s);
            }
        }
        best
    }

    fn remap_span(&self, s: &mut DiagSpan, main: &str) {
        if s.file != main {
            return;
        }
        let (a, b) = (s.start.offset as usize, s.end.offset as usize);
        if a == 0 && b == 0 {
            return;
        }
        let Some(seg) = self.locate(a) else {
            return;
        };
        let file = &self.files[seg.file];
        let map = |x: usize| seg.orig + x.clamp(seg.start, seg.end) - seg.start;
        s.start = file.pos(map(a) as u32);
        s.end = file.pos(map(b.max(a)) as u32);
        s.file = file.name.clone();
    }

    fn remap_edit(&self, e: &mut Edit, main: &str) {
        if e.file != main {
            return;
        }
        let (a, b) = (e.start.offset as usize, e.end.offset as usize);
        let Some(seg) = self.locate(a) else {
            return;
        };
        let map = |x: usize| seg.orig + x.clamp(seg.start, seg.end) - seg.start;
        e.start.offset = map(a) as u32;
        e.end.offset = map(b.max(a)) as u32;
        e.file = self.files[seg.file].name.clone();
    }
}

/// Fornitore opzionale di sorgenti in memoria (es. buffer non salvati dell'editor).
pub type SourceProvider<'a> = &'a dyn Fn(&Path) -> Option<String>;

/// Espande gli `use "file";` di `normalized` (sorgente gia' normalizzato del file `file_name`).
/// Senza alcun `use "..."` restituisce il testo invariato.
pub fn expand(file_name: &str, normalized: &str) -> Expansion {
    expand_with_provider(file_name, normalized, None, None)
}

/// Come [`expand`], ma permette di leggere i file importati da un fornitore in memoria
/// (es. buffer non salvati) e/o di vincolare gli import dentro `project_root`.
pub fn expand_with_provider(
    file_name: &str,
    normalized: &str,
    provider: Option<SourceProvider<'_>>,
    project_root: Option<&Path>,
) -> Expansion {
    if !mentions_file_use(normalized) {
        return Expansion::identity(normalized);
    }
    let mut ctx = Ctx {
        files: vec![SourceFile::new(file_name, normalized)],
        segments: Vec::new(),
        out: String::new(),
        diags: Vec::new(),
        done: HashSet::new(),
        stack: Vec::new(),
        provider,
        project_root: project_root.map(|p| p.canonicalize().unwrap_or_else(|_| p.to_path_buf())),
    };
    let main_path = Path::new(file_name);
    if let Ok(c) = main_path.canonicalize() {
        ctx.done.insert(c.clone());
        ctx.stack.push(c);
    }
    let dir = dir_of(main_path);
    ctx.emit_file(0, &dir, 0);
    Expansion {
        text: ctx.out,
        diagnostics: ctx.diags,
        files: ctx.files,
        segments: ctx.segments,
    }
}

struct UseRef {
    start: usize,
    end: usize,
    path: String,
    plain: bool,
}

struct Ctx<'a> {
    files: Vec<SourceFile>,
    segments: Vec<Segment>,
    out: String,
    diags: Vec<Diagnostic>,
    /// File gia' inclusi (percorsi canonici): ogni file entra una sola volta.
    done: HashSet<PathBuf>,
    /// Catena di inclusione corrente, per riconoscere i cicli.
    stack: Vec<PathBuf>,
    provider: Option<SourceProvider<'a>>,
    project_root: Option<PathBuf>,
}

impl Ctx<'_> {
    fn emit_file(&mut self, idx: usize, dir: &Path, depth: usize) {
        let src = self.files[idx].text.clone();
        let module = parse(&self.files[idx]).module;
        let mut text = src.clone();
        if idx > 0 {
            if let Some((_, _, sp)) = module.version {
                let end = skip_semi(&src, sp.end);
                text = blanked(&src, pragma_start(&src, sp.start), end);
            }
            if let Some(u) = &module.unit
                && let Some(start) = src[..u.span.start].rfind("unit")
            {
                text = blanked(&text, start, skip_semi(&src, u.span.end));
            }
            self.check_library_items(idx, &module);
        }
        let mut uses: Vec<UseRef> = module
            .items
            .iter()
            .filter_map(|it| match &it.kind {
                ItemKind::Use {
                    source: UseSource::FilePath(p),
                    target,
                } => Some(UseRef {
                    start: it.span.start,
                    end: it.span.end,
                    path: p.clone(),
                    plain: matches!(target, UseTarget::Module),
                }),
                _ => None,
            })
            .collect();
        uses.sort_by_key(|u| u.start);
        let mut cur = 0usize;
        for u in &uses {
            if u.start < cur || u.end > text.len() {
                continue;
            }
            self.push_text(idx, &text, cur, u.start);
            cur = u.end;
            self.include(idx, dir, u, depth);
        }
        self.push_text(idx, &text, cur, text.len());
    }

    fn push_text(&mut self, idx: usize, text: &str, a: usize, b: usize) {
        if a >= b {
            return;
        }
        let start = self.out.len();
        self.out.push_str(&text[a..b]);
        self.segments.push(Segment {
            start,
            end: self.out.len(),
            file: idx,
            orig: a,
        });
    }

    fn include(&mut self, from: usize, dir: &Path, u: &UseRef, depth: usize) {
        let sp = self.files[from].span(u.start as u32, u.end as u32);
        if !u.plain {
            self.diags.push(Diagnostic::new(
                "E3413",
                format!(
                    "`use \"{}\"` accepts only the plain form `use \"path\";`",
                    u.path
                ),
                sp,
            ));
            return;
        }
        let raw_path = Path::new(&u.path);
        let full = if raw_path.is_absolute() {
            raw_path.to_path_buf()
        } else {
            dir.join(raw_path)
        };
        let canon = full
            .canonicalize()
            .unwrap_or_else(|_| normalize_lexical(&full));
        if let Some(root) = &self.project_root
            && !canon.starts_with(root)
        {
            self.diags.push(Diagnostic::new(
                "E3410",
                format!(
                    "cannot read imported file `{}`: path is outside project root",
                    full.display()
                ),
                sp,
            ));
            return;
        }
        if let Some(pos) = self.stack.iter().position(|p| *p == canon) {
            let mut chain: Vec<String> = self.stack[pos..].iter().map(|p| short_name(p)).collect();
            chain.push(short_name(&canon));
            self.diags.push(Diagnostic::new(
                "E3411",
                format!("import cycle: {}", chain.join(" -> ")),
                sp,
            ));
            return;
        }
        if depth >= MAX_DEPTH {
            self.diags.push(Diagnostic::new(
                "E3411",
                format!("`use` nested deeper than {MAX_DEPTH} levels"),
                sp,
            ));
            return;
        }
        if self.done.contains(&canon) {
            return;
        }
        let provided = self.provider.and_then(|p| p(&full).or_else(|| p(&canon)));
        let raw = match provided {
            Some(s) => s,
            None => match std::fs::read_to_string(&full) {
                Ok(s) => s,
                Err(e) => {
                    self.diags.push(Diagnostic::new(
                        "E3410",
                        format!("cannot read imported file `{}`: {e}", full.display()),
                        sp,
                    ));
                    return;
                }
            },
        };
        self.done.insert(canon.clone());
        self.stack.push(canon);
        self.files.push(SourceFile::new(
            full.display().to_string(),
            normalize_source(&raw),
        ));
        let idx = self.files.len() - 1;
        let sub = dir_of(&full);
        self.emit_file(idx, &sub, depth + 1);
        self.stack.pop();
        if !self.out.ends_with('\n') {
            self.out.push('\n');
        }
    }

    fn check_library_items(&mut self, idx: usize, module: &Module) {
        for it in &module.items {
            let what = match &it.kind {
                ItemKind::Fn { .. } | ItemKind::Const { .. } | ItemKind::Use { .. } => continue,
                ItemKind::Meta { .. } => "meta",
                ItemKind::Process { .. } => "process",
                ItemKind::Param { .. } => "param",
                ItemKind::Part { .. } => "part",
                ItemKind::Assembly { .. } => "assembly",
                ItemKind::Plate { .. } => "plate",
                ItemKind::TopStmt(_) => "statement",
            };
            let sp = self.files[idx].span(it.span.start as u32, it.span.end as u32);
            self.diags.push(Diagnostic::new(
                "E3412",
                format!("`{what}` is not allowed in an imported library"),
                sp,
            ));
        }
    }
}

fn dialect_of(id: usize, m: &Module) -> FileDialect {
    FileDialect {
        id,
        implicit: matches!(m.version, Some((2, _, _))),
        length: match &m.unit {
            Some(u) if u.name == "cm" => "cm",
            _ => "mm",
        },
    }
}

fn dir_of(p: &Path) -> PathBuf {
    match p.parent() {
        Some(d) => d.to_path_buf(),
        None => PathBuf::new(),
    }
}

fn short_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.display().to_string())
}

/// Normalizza `.` e `..` senza accedere al disco (usato per il controllo di confine sui file in memoria).
fn normalize_lexical(path: &Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c.as_os_str()),
        }
    }
    out
}

/// Vero se il testo contiene qualcosa come `use "`: evita il doppio parsing negli altri casi.
fn mentions_file_use(t: &str) -> bool {
    let b = t.as_bytes();
    let mut i = 0;
    while let Some(p) = t[i..].find("use") {
        let mut j = i + p + 3;
        while j < b.len() && b[j].is_ascii_whitespace() {
            j += 1;
        }
        if j < b.len() && b[j] == b'"' {
            return true;
        }
        i += p + 3;
    }
    false
}

/// Il parser riporta come span della versione solo il numero (`1.2`): risale alla parola `sloth`.
fn pragma_start(src: &str, start: usize) -> usize {
    let starts_with_digit = src[start..].starts_with(|c: char| c.is_ascii_digit());
    let head = src[..start].trim_end();
    if starts_with_digit && head.ends_with("sloth") {
        head.len() - "sloth".len()
    } else {
        start
    }
}

/// Se subito dopo `end` (a parte gli spazi) c'e' un `;` e lo span non lo include, lo include.
fn skip_semi(src: &str, end: usize) -> usize {
    let end = end.min(src.len());
    if src[..end].trim_end().ends_with(';') {
        return end;
    }
    let rest = &src[end..];
    let t = rest.trim_start();
    if t.starts_with(';') {
        end + (rest.len() - t.len()) + 1
    } else {
        end
    }
}

/// Copia di `text` con `[a, b)` sostituito da spazi (gli a-capo restano): gli offset non cambiano.
fn blanked(text: &str, a: usize, b: usize) -> String {
    if a > b || b > text.len() || !text.is_char_boundary(a) || !text.is_char_boundary(b) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..a]);
    for ch in text[a..b].chars() {
        if ch == '\n' {
            out.push('\n');
        } else {
            for _ in 0..ch.len_utf8() {
                out.push(' ');
            }
        }
    }
    out.push_str(&text[b..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_supplies_unsaved_import() {
        let project = std::env::temp_dir().join("sloth-provider-test");
        let main = project.join("main.sloth");
        let lib = project.join("lib.sloth");
        let src = "sloth 1.2;\nuse \"lib.sloth\";\npart P() { box(size: [W, 10mm, 10mm]) }\n";
        let provider = |p: &Path| {
            if p == lib {
                Some("sloth 1.2;\nconst W = 25mm;\n".to_string())
            } else {
                None
            }
        };
        let exp = expand_with_provider(
            &main.to_string_lossy(),
            src,
            Some(&provider),
            Some(&project),
        );
        assert!(
            !exp.has_errors(),
            "unexpected import errors: {:?}",
            exp.diagnostics
        );
        assert!(exp.text.contains("const W = 25mm;"));
    }

    #[test]
    fn rejects_import_outside_project_root() {
        let project = std::env::temp_dir().join("sloth-boundary-test");
        let main = project.join("main.sloth");
        let src = "sloth 1.2;\nuse \"../secret.sloth\";\n";
        let exp = expand_with_provider(&main.to_string_lossy(), src, None, Some(&project));
        assert!(exp.has_errors());
        assert!(
            exp.diagnostics
                .iter()
                .any(|d| d.code == "SLO-E3410" && d.message.contains("outside project root"))
        );
    }
}
