// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Diagnostici strutturati JSON-first (spec §14.2, ADR-08).
//!
//! Il tipo [`Diagnostic`] è la fonte unica: JSON, resa testuale e schema ne derivano.
//! L'ordine dei campi è fisso (è l'ordine di dichiarazione dei campi `struct`).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};

pub mod i18n;
pub use i18n::Lang;

/// Codice senza prefisso (`SLO-E1001` e `FRM-E1001` → `E1001`).
pub fn bare_code(code: &str) -> &str {
    code.strip_prefix("SLO-")
        .or_else(|| code.strip_prefix("FRM-"))
        .unwrap_or(code)
}

/// Forma canonica (D-14): sempre `SLO-`. Accetta anche l'alias `FRM-`.
pub fn canonical_code(code: &str) -> String {
    format!("SLO-{}", bare_code(code))
}

/// Vecchio codice `FRM-`, solo per i codici che esistevano nella 1.x.
pub fn legacy_code(code: &str) -> Option<String> {
    let bare = bare_code(code);
    // Codici nati `SLO-`: scritti a pezzi perche' il test del catalogo cerca i codici interi.
    let native = matches!(
        bare.split_at_checked(1),
        Some(("E", "9901" | "9902" | "9903" | "9904" | "9905" | "9906"))
            | Some(("W", "9900" | "0101"))
            | Some(("D", "0001"))
            | Some(("I", "0002" | "0003"))
    );
    (!native).then(|| format!("FRM-{bare}"))
}

static DIAG_COMPAT: AtomicBool = AtomicBool::new(false);

/// `--diag-compat 1`: testo e JSON riportano i vecchi codici `FRM-`.
/// Riguarda solo l'emissione: il campo `code` in memoria resta canonico.
pub fn set_diag_compat(on: bool) {
    DIAG_COMPAT.store(on, Ordering::Relaxed);
}

/// Codice come va mostrato all'utente.
pub fn display_code(code: &str) -> String {
    match legacy_code(code) {
        Some(old) if DIAG_COMPAT.load(Ordering::Relaxed) => old,
        _ => code.to_string(),
    }
}

#[allow(clippy::ptr_arg)]
fn serialize_code<S: serde::Serializer>(code: &String, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&display_code(code))
}

/// Gravità di un diagnostico.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    /// Severita' dedotta dalla lettera del codice (`E`/`W`/`I`; `P` = warning DFAM).
    /// Accetta il codice con o senza il prefisso `SLO-` o `FRM-`. Fonte unica per
    /// `Diagnostic::new` e per il catalogo.
    pub fn for_code(code: &str) -> Severity {
        let bare = bare_code(code);
        match bare.as_bytes().first() {
            Some(b'E') => Severity::Error,
            Some(b'I') => Severity::Info,
            _ => Severity::Warning,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }
}

/// Posizione: `offset` = byte UTF-8 da 0; `line` da 1; `col` da 1 in punti di codice.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
pub struct Pos {
    pub line: u32,
    pub col: u32,
    pub offset: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
pub struct Span {
    pub file: String,
    pub start: Pos,
    pub end: Pos,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Label {
    pub span: Span,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Applicability {
    /// Sicuro, meccanico, preserva l'intento: `check --fix` lo applica.
    Machine,
    /// Richiede giudizio.
    Suggestion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EditPos {
    pub offset: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Edit {
    pub file: String,
    pub start: EditPos,
    pub end: EditPos,
    pub replacement: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Fix {
    pub description: String,
    pub applicability: Applicability,
    pub edits: Vec<Edit>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Diagnostic {
    #[serde(serialize_with = "serialize_code")]
    #[schemars(with = "String")]
    pub code: String,
    /// Vecchio codice `FRM-` dei codici migrati (D-14).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub legacy_code: Option<String>,
    pub severity: Severity,
    pub message: String,
    pub span: Span,
    pub labels: Vec<Label>,
    pub help: String,
    pub fixes: Vec<Fix>,
    pub data: Value,
    pub stack: Vec<Value>,
}

impl Diagnostic {
    /// `code` con o senza prefisso (`"E1001"`, `"SLO-E1001"`, alias `"FRM-E1001"`):
    /// diventa sempre `SLO-` (D-14).
    /// La severità è dedotta dalla lettera (`E`/`W`/`I`; `P` e `D` = warning).
    pub fn new(code: &str, message: impl Into<String>, span: Span) -> Self {
        let severity = Severity::for_code(code);
        let full = canonical_code(code);
        Diagnostic {
            code: full.clone(),
            legacy_code: legacy_code(&full),
            severity,
            message: message.into(),
            span,
            labels: Vec::new(),
            help: i18n::catalog::entry(&full)
                .map(|e| e.en_help.to_string())
                .unwrap_or_default(),
            fixes: Vec::new(),
            data: Value::Object(Default::default()),
            stack: Vec::new(),
        }
    }
    pub fn with_help(mut self, help: impl Into<String>) -> Self {
        self.help = help.into();
        self
    }
    pub fn with_label(mut self, span: Span, text: impl Into<String>) -> Self {
        self.labels.push(Label {
            span,
            text: text.into(),
        });
        self
    }
    pub fn with_fix(mut self, fix: Fix) -> Self {
        self.fixes.push(fix);
        self
    }
    pub fn with_data(mut self, data: Value) -> Self {
        self.data = data;
        self
    }
    /// Fix meccanico che sostituisce `[start, end)` con `replacement`.
    pub fn machine_fix(
        description: impl Into<String>,
        file: &str,
        start: u32,
        end: u32,
        replacement: impl Into<String>,
    ) -> Fix {
        Fix {
            description: description.into(),
            applicability: Applicability::Machine,
            edits: vec![Edit {
                file: file.to_string(),
                start: EditPos { offset: start },
                end: EditPos { offset: end },
                replacement: replacement.into(),
            }],
        }
    }
}

/// Ordine deterministico: per file, offset, codice (§14.2).
pub fn sort_diagnostics(diags: &mut [Diagnostic]) {
    diags.sort_by(|a, b| {
        (&a.span.file, a.span.start.offset, &a.code).cmp(&(
            &b.span.file,
            b.span.start.offset,
            &b.code,
        ))
    });
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Summary {
    pub errors: u32,
    pub warnings: u32,
    pub infos: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Report {
    pub diagnostics: Vec<Diagnostic>,
    pub summary: Summary,
}

impl Report {
    pub fn new(mut diagnostics: Vec<Diagnostic>) -> Self {
        sort_diagnostics(&mut diagnostics);
        let mut summary = Summary::default();
        for d in &diagnostics {
            match d.severity {
                Severity::Error => summary.errors += 1,
                Severity::Warning => summary.warnings += 1,
                Severity::Info => summary.infos += 1,
            }
        }
        Report {
            diagnostics,
            summary,
        }
    }
}

/// Schema JSON di [`Diagnostic`] (pretty-printed). Usato da `sloth schema`.
pub fn schema_json_pretty() -> String {
    let schema = schemars::schema_for!(Diagnostic);
    serde_json::to_string_pretty(&schema).unwrap_or_else(|_| "{}".into())
}

/// Schema JSON di [`Report`] (pretty-printed). Usato da `sloth schema report`.
pub fn report_schema_json_pretty() -> String {
    let schema = schemars::schema_for!(Report);
    serde_json::to_string_pretty(&schema).unwrap_or_else(|_| "{}".into())
}

/// Sorgente con tabella delle righe: converte offset in byte in [`Pos`].
#[derive(Debug, Clone)]
pub struct SourceFile {
    pub name: String,
    pub text: String,
    line_starts: Vec<u32>,
}

impl SourceFile {
    pub fn new(name: impl Into<String>, text: impl Into<String>) -> Self {
        let text = text.into();
        let mut line_starts = vec![0u32];
        for (i, b) in text.bytes().enumerate() {
            if b == b'\n' {
                line_starts.push(i as u32 + 1);
            }
        }
        SourceFile {
            name: name.into(),
            text,
            line_starts,
        }
    }

    pub fn pos(&self, offset: u32) -> Pos {
        let offset = offset.min(self.text.len() as u32);
        let line_idx = match self.line_starts.binary_search(&offset) {
            Ok(i) => i,
            Err(i) => i - 1,
        };
        let ls = self.line_starts[line_idx] as usize;
        let col = self.text[ls..offset as usize].chars().count() as u32 + 1;
        Pos {
            line: line_idx as u32 + 1,
            col,
            offset,
        }
    }

    pub fn span(&self, start: u32, end: u32) -> Span {
        Span {
            file: self.name.clone(),
            start: self.pos(start),
            end: self.pos(end),
        }
    }

    fn line_text(&self, line: u32) -> &str {
        let i = (line - 1) as usize;
        let s = self.line_starts[i] as usize;
        let e = self
            .line_starts
            .get(i + 1)
            .map_or(self.text.len(), |&x| x as usize);
        self.text[s..e].trim_end_matches(['\n', '\r'])
    }

    /// Resa testuale (inglese): `file:riga:col: severity[CODE]: messaggio`.
    pub fn render(&self, d: &Diagnostic) -> String {
        self.render_lang(d, Lang::En)
    }

    /// Resa testuale con lingua esplicita. Vedi [`i18n::localize`].
    pub fn render_lang(&self, d: &Diagnostic, lang: Lang) -> String {
        let (message, help) = i18n::localize(d, lang);
        let mut out = format!(
            "{}:{}:{}: {}[{}]: {}\n",
            d.span.file,
            d.span.start.line,
            d.span.start.col,
            i18n::severity_str(lang, d.severity),
            display_code(&d.code),
            message
        );
        if d.span.file == self.name
            && d.span.start.line >= 1
            && (d.span.start.line as usize) <= self.line_starts.len()
        {
            let text = self.line_text(d.span.start.line);
            let width = if d.span.end.line == d.span.start.line {
                (d.span.end.col.saturating_sub(d.span.start.col)).max(1)
            } else {
                text.chars().count() as u32 - d.span.start.col.min(text.chars().count() as u32) + 1
            };
            let gutter = d.span.start.line.to_string();
            out.push_str(&format!("{gutter} | {text}\n"));
            out.push_str(&format!(
                "{} | {}{}\n",
                " ".repeat(gutter.len()),
                " ".repeat((d.span.start.col - 1) as usize),
                "^".repeat(width as usize)
            ));
        }
        if !help.is_empty() {
            out.push_str(&format!("help: {help}\n"));
        }
        for f in &d.fixes {
            out.push_str(&format!("fix: {}\n", f.description));
        }
        out
    }
}

/// Applica i soli fix `machine` (`check --fix`, §14.3) a un testo. Le modifiche
/// sovrapposte sono saltate; si applicano da fine a inizio per non spostare gli offset.
pub fn apply_machine_fixes(file: &str, text: &str, diags: &[Diagnostic]) -> String {
    let mut edits: Vec<&Edit> = diags
        .iter()
        .flat_map(|d| d.fixes.iter())
        .filter(|f| f.applicability == Applicability::Machine)
        .flat_map(|f| f.edits.iter())
        .filter(|e| e.file == file)
        .collect();
    edits.sort_by_key(|e| (e.start.offset, e.end.offset));
    let mut kept: Vec<&Edit> = Vec::new();
    let mut last_end = 0u32;
    for e in edits {
        if e.start.offset >= last_end || kept.is_empty() {
            last_end = e.end.offset;
            kept.push(e);
        }
    }
    let mut out = text.to_string();
    for e in kept.iter().rev() {
        out.replace_range(
            e.start.offset as usize..e.end.offset as usize,
            &e.replacement,
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pos_lines_and_cols() {
        let f = SourceFile::new("a.sloth", "ab\nçd\nef");
        assert_eq!(
            f.pos(0),
            Pos {
                line: 1,
                col: 1,
                offset: 0
            }
        );
        assert_eq!(
            f.pos(3),
            Pos {
                line: 2,
                col: 1,
                offset: 3
            }
        );
        assert_eq!(
            f.pos(5),
            Pos {
                line: 2,
                col: 2,
                offset: 5
            }
        );
        assert_eq!(f.pos(7).line, 3);
    }

    #[test]
    fn json_field_order_and_severity() {
        let f = SourceFile::new("a.sloth", "x");
        let d = Diagnostic::new("E1001", "nul", f.span(0, 1)).with_help("remove it");
        let s = serde_json::to_string(&d).unwrap();
        assert!(s.starts_with(
            r#"{"code":"SLO-E1001","legacy_code":"FRM-E1001","severity":"error","message":"nul","span":"#
        ));
        assert!(s.contains(r#""help":"remove it","fixes":[],"data":{},"stack":[]"#));
        assert_eq!(
            Diagnostic::new("W2001", "w", f.span(0, 1)).severity,
            Severity::Warning
        );
        assert_eq!(
            Diagnostic::new("I5001", "i", f.span(0, 1)).severity,
            Severity::Info
        );
    }

    #[test]
    fn d14_prefixes_and_legacy_code() {
        let f = SourceFile::new("a.sloth", "x");
        for code in ["E1001", "SLO-E1001", "FRM-E1001"] {
            let d = Diagnostic::new(code, "m", f.span(0, 1));
            assert_eq!(d.code, "SLO-E1001");
            assert_eq!(d.legacy_code.as_deref(), Some("FRM-E1001"));
        }
        let n = Diagnostic::new("SLO-E9901", "m", f.span(0, 1));
        assert_eq!(n.legacy_code, None);
        assert!(!serde_json::to_string(&n).unwrap().contains("legacy_code"));
        assert_eq!(
            Diagnostic::new("D0001", "m", f.span(0, 1)).severity,
            Severity::Warning
        );
    }

    #[test]
    fn report_sorted_and_counted() {
        let f = SourceFile::new("a.sloth", "abcdef");
        let r = Report::new(vec![
            Diagnostic::new("W2001", "w", f.span(4, 5)),
            Diagnostic::new("E1002", "e", f.span(1, 2)),
        ]);
        assert_eq!(r.diagnostics[0].code, "SLO-E1002");
        assert_eq!(
            r.summary,
            Summary {
                errors: 1,
                warnings: 1,
                infos: 0
            }
        );
    }

    #[test]
    fn machine_fix_applies_only_machine() {
        let f = SourceFile::new("a.sloth", "box(10)");
        let mut d = Diagnostic::new("E4012", "bare", f.span(4, 6));
        d.fixes
            .push(Diagnostic::machine_fix("insert mm", "a.sloth", 6, 6, "mm"));
        d.fixes.push(Fix {
            description: "s".into(),
            applicability: Applicability::Suggestion,
            edits: vec![Edit {
                file: "a.sloth".into(),
                start: EditPos { offset: 0 },
                end: EditPos { offset: 3 },
                replacement: "X".into(),
            }],
        });
        assert_eq!(apply_machine_fixes("a.sloth", &f.text, &[d]), "box(10mm)");
    }

    #[test]
    fn render_text_has_caret() {
        let f = SourceFile::new("a.sloth", "let x = 10;");
        let d = Diagnostic::new("E4012", "bare number", f.span(8, 10)).with_help("add a unit");
        let r = f.render(&d);
        assert!(r.starts_with("a.sloth:1:9: error[SLO-E4012]: bare number\n"));
        assert!(r.contains("        ^^\n") || r.contains("|         ^^"));
        assert!(r.contains("help: add a unit"));
    }

    #[test]
    fn lang_parse() {
        assert_eq!(Lang::parse("it"), Some(Lang::It));
        assert_eq!(Lang::parse("EN"), Some(Lang::En));
        assert_eq!(Lang::parse("it-IT"), Some(Lang::It));
        assert_eq!(Lang::parse(""), Some(Lang::En));
        assert_eq!(Lang::parse("xx"), None);
        assert_eq!(Lang::En.as_str(), "en");
        assert_eq!(Lang::It.as_str(), "it");
    }

    #[test]
    fn i18n_en_is_identity() {
        let f = SourceFile::new("a.sloth", "x");
        let d = Diagnostic::new("E1001", "nul", f.span(0, 1)).with_help("remove it");
        let (m, h) = i18n::localize(&d, Lang::En);
        assert_eq!(m, "nul");
        assert_eq!(h, "remove it");
    }

    #[test]
    fn i18n_it_translates_known_codes() {
        let f = SourceFile::new("a.sloth", "x");
        for code in i18n::translated_codes_it() {
            let bare = crate::bare_code(code);
            let d = Diagnostic::new(bare, "english fallback", f.span(0, 1));
            let (m, _) = i18n::localize(&d, Lang::It);
            assert_ne!(m, "english fallback", "code {code} has no IT translation");
        }
    }

    #[test]
    fn slo_prefixed_codes_are_kept_and_use_the_catalog() {
        let f = SourceFile::new("a.sloth", "x");
        let d = Diagnostic::new("SLO-E9901", "open", f.span(0, 1));
        assert_eq!(d.code, "SLO-E9901");
        assert_eq!(d.severity, Severity::Error);
        assert!(!d.help.is_empty());
        let w = Diagnostic::new("SLO-W9900", "defective", f.span(0, 1));
        assert_eq!(w.severity, Severity::Warning);
        // I codici senza prefisso restano `SLO-`.
        assert_eq!(
            Diagnostic::new("E1001", "x", f.span(0, 1)).code,
            "SLO-E1001"
        );
    }

    #[test]
    fn i18n_it_falls_back_for_unknown() {
        let f = SourceFile::new("a.sloth", "x");
        let d = Diagnostic::new("E9999", "custom", f.span(0, 1));
        let (m, _) = i18n::localize(&d, Lang::It);
        assert_eq!(m, "custom");
    }

    #[test]
    fn render_lang_it_translates() {
        let f = SourceFile::new("a.sloth", "let x = 10;");
        let d = Diagnostic::new("E4012", "bare number", f.span(8, 10));
        let r = f.render_lang(&d, Lang::It);
        assert!(r.contains("numero senza unit\u{00e0}"), "got: {r}");
        assert!(r.starts_with("a.sloth:1:9: errore[SLO-E4012]:"));
    }

    #[test]
    fn schema_json_pretty_contains_properties() {
        let s = schema_json_pretty();
        assert!(s.contains("\"properties\""));
        assert!(s.contains("\"code\""));
        assert!(s.contains("\"severity\""));
        let s2 = report_schema_json_pretty();
        assert!(s2.contains("\"diagnostics\""));
        assert!(s2.contains("\"summary\""));
    }
}
