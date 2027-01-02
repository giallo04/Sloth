// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! `sloth fmt --migrate` (US-02 AC-08): porta un file 1.x a `sloth 2.0;` togliendo i suffissi
//! `mm` e `deg` che l'inferenza sa ricostruire. Modifica solo il testo dei suffissi e
//! dell'intestazione: commenti e impaginazione restano.
//!
//! Il file è analizzato da solo (RFC A1, regola 5): ciò che dipende da un `use` resta col suffisso.

use sloth_diag::{Diagnostic, Report, SourceFile, Span as DiagSpan};
use sloth_lower::sugar;
use sloth_lower::units::{self, FileDialect, Inferred};
use sloth_syntax::ast::{CallArg, Expr, ExprKind, ItemKind, Module};
use sloth_syntax::{format_module, normalize_source, parse};
use std::collections::HashSet;

/// Un suffisso candidato: span del letterale nel sorgente originale.
struct Suffix {
    start: usize,
    end: usize,
    len: usize,
}

fn literals(m: &mut Module) -> Vec<Expr> {
    let mut out = Vec::new();
    units::walk_module(m, &mut |e| {
        if matches!(
            e.kind,
            ExprKind::Int(_) | ExprKind::Num(_) | ExprKind::Quantity { .. }
        ) {
            out.push(e.clone());
        }
    });
    out
}

/// Zero con o senza unità è lo stesso valore: si confronta come `0`.
pub(crate) fn canonical(mut m: Module) -> String {
    units::walk_module(&mut m, &mut |e| {
        let zero = match &e.kind {
            ExprKind::Int(i) => *i == 0,
            ExprKind::Num(n) => *n == 0.0,
            ExprKind::Quantity { value, unit } => *value == 0.0 && (unit == "mm" || unit == "deg"),
            _ => false,
        };
        if zero {
            e.kind = ExprKind::Int(0);
        }
    });
    format_module(&m)
}

fn infer_alone(sf: &SourceFile, m: &Module) -> Inferred {
    let dialect = |_| FileDialect {
        id: 0,
        implicit: true,
        length: "mm",
    };
    units::infer(sf, m, &dialect, &|off| sf.pos(off as u32).line)
}

const KEEP_SUFFIXES: &str = "keep the unit suffixes and write `sloth 2.0;` by hand";

/// Testo con `sloth 2.0;` e senza i suffissi non in `keep`, più l'inizio di ogni suffisso
/// tolto nel nuovo testo.
fn rewrite(
    src: &str,
    version: (usize, usize),
    suffixes: &[Suffix],
    keep: &HashSet<usize>,
) -> (String, Vec<(usize, usize)>) {
    let mut out = String::with_capacity(src.len());
    out.push_str(&src[..version.0]);
    out.push_str("2.0");
    let mut cur = version.1;
    let mut removed = Vec::new();
    for (i, s) in suffixes.iter().enumerate() {
        if keep.contains(&i) {
            continue;
        }
        out.push_str(&src[cur..s.end - s.len]);
        let at = out.len() - (s.end - s.len - s.start);
        removed.push((at, i));
        cur = s.end;
    }
    out.push_str(&src[cur..]);
    (out, removed)
}

/// MSG-02: riga, motivo e modifica manuale suggerita.
fn not_migratable(sf: &SourceFile, at: usize, why: &str, fix: &str) -> Report {
    let span: DiagSpan = sf.span(at as u32, at as u32);
    Report::new(vec![
        Diagnostic::new(
            "E2007",
            format!(
                "line {}: cannot migrate automatically ({why})",
                span.start.line
            ),
            span,
        )
        .with_help(format!("edit by hand: {fix}")),
    ])
}

/// Primitive che in 1.x poggiano su z = 0, con l'indice posizionale di `align` (A9).
const ON_BED: [(&str, Option<usize>); 7] = [
    ("box", Some(1)),
    ("sphere", None),
    ("cylinder", None),
    ("capsule", None),
    ("torus", Some(2)),
    ("rounded_box", Some(2)),
    ("chamfer_box", Some(2)),
];

/// Rende espliciti nel testo 1.x i default che in 2.0 cambiano: è un no-op in 1.x.
fn pin_defaults(sf: &SourceFile, src: &str, m: &mut Module) -> Result<String, Report> {
    let user: HashSet<String> = m
        .items
        .iter()
        .filter_map(|it| match &it.kind {
            ItemKind::Fn { name, .. } => Some(name.name.clone()),
            _ => None,
        })
        .collect();
    let mut inserts: Vec<(usize, &str)> = Vec::new();
    let mut manual: Option<usize> = None;
    units::walk_module(m, &mut |e| {
        let ExprKind::Call { callee, args } = &e.kind else {
            return;
        };
        let ExprKind::Ident(name) = &callee.kind else {
            return;
        };
        if user.contains(name) {
            return;
        }
        let named = |n: &str| {
            args.iter()
                .any(|a: &CallArg| a.name.as_ref().is_some_and(|k| k.name == n))
        };
        let positionals = args.iter().filter(|a| a.name.is_none()).count();
        if name == "ellipse"
            && (named("size")
                || (args.len() == 1 && matches!(args[0].value.kind, ExprKind::List(_))))
        {
            manual = Some(e.span.start);
            return;
        }
        let Some((_, align_at)) = ON_BED.iter().find(|p| p.0 == name) else {
            return;
        };
        if name == "cylinder"
            && let Some(second) = args.iter().filter(|a| a.name.is_none()).nth(1)
        {
            inserts.push((second.span.start, "d: "));
        }
        if named("align") || align_at.is_some_and(|i| positionals > i) {
            return;
        }
        match args.last() {
            Some(last) => inserts.push((last.span.end, ", align: \"bottom\"")),
            None => inserts.push((e.span.end.saturating_sub(1), "align: \"bottom\"")),
        }
    });
    if let Some(at) = manual {
        return Err(not_migratable(
            sf,
            at,
            "`ellipse` with total sizes has no automatic form",
            "write `ellipse(rx, ry)` with half of each size",
        ));
    }
    inserts.sort_by_key(|a| std::cmp::Reverse(a.0));
    let mut out = src.to_string();
    for (at, text) in inserts {
        out.insert_str(at, text);
    }
    Ok(out)
}

/// Il programma dopo le riscritture 2.0 e l'inferenza delle unità, senza impaginazione.
fn lowered(file_name: &str, text: &str) -> Option<String> {
    let sf = SourceFile::new(file_name, text);
    let parsed = parse(&sf);
    if Report::new(parsed.diagnostics).summary.errors > 0 {
        return None;
    }
    let mut module = parsed.module;
    if Report::new(sugar::apply(&sf, &mut module, &|_| true))
        .summary
        .errors
        > 0
    {
        return None;
    }
    let inferred = infer_alone(&sf, &module);
    if !inferred.diagnostics.is_empty() {
        return None;
    }
    units::apply(&mut module, &inferred);
    Some(canonical(module))
}

/// `--compact` su un file già 2.0: toglie un suffisso alla volta, solo se il programma
/// resta identico.
fn compact(file_name: &str, text: String) -> String {
    let sf = SourceFile::new(file_name, &text);
    let mut module = parse(&sf).module;
    if module.unit.is_some() {
        return text;
    }
    let Some(want) = lowered(file_name, &text) else {
        return text;
    };
    let mut suffixes: Vec<(usize, usize)> = literals(&mut module)
        .iter()
        .filter_map(|e| match &e.kind {
            ExprKind::Quantity { unit, .. }
                if (unit == "mm" || unit == "deg")
                    && text
                        .get(e.span.start..e.span.end)
                        .is_some_and(|t| t.ends_with(unit.as_str())) =>
            {
                Some((e.span.end - unit.len(), e.span.end))
            }
            _ => None,
        })
        .collect();
    // dal fondo: gli offset che precedono restano validi
    suffixes.sort_by_key(|a| std::cmp::Reverse(a.0));
    suffixes.dedup();
    let mut cur = text;
    for (start, end) in suffixes {
        let mut next = cur.clone();
        next.replace_range(start..end, "");
        if lowered(file_name, &next).as_deref() == Some(want.as_str()) {
            cur = next;
        }
    }
    cur
}

/// Restituisce il sorgente migrato. Un file già 2.0 torna invariato.
pub fn migrate_source(file_name: &str, raw_source: &str) -> Result<String, Report> {
    migrate_source_with(file_name, raw_source, false)
}

/// Come [`migrate_source`]; con `compact_units` toglie le unità ridondanti anche dai file 2.0.
pub fn migrate_source_with(
    file_name: &str,
    raw_source: &str,
    compact_units: bool,
) -> Result<String, Report> {
    let normalized = normalize_source(raw_source);
    let sf = SourceFile::new(file_name, &normalized);
    let parsed = parse(&sf);
    let report = Report::new(parsed.diagnostics);
    if report.summary.errors > 0 {
        return Err(report);
    }
    let mut module = parsed.module;
    match module.version {
        Some((2, _, _)) if compact_units => Ok(compact(file_name, normalized)),
        Some((2, _, _)) => Ok(normalized),
        _ => {
            let pinned = pin_defaults(&sf, &normalized, &mut module)?;
            migrate_pinned(file_name, &pinned)
        }
    }
}

fn migrate_pinned(file_name: &str, raw_source: &str) -> Result<String, Report> {
    let normalized = normalize_source(raw_source);
    let sf = SourceFile::new(file_name, &normalized);
    let parsed = parse(&sf);
    let report = Report::new(parsed.diagnostics);
    if report.summary.errors > 0 {
        return Err(report);
    }
    let mut original = parsed.module;
    let Some((major, _, vspan)) = original.version else {
        return Err(not_migratable(
            &sf,
            0,
            "missing `sloth` header",
            "add `sloth 1.2;` as the first statement",
        ));
    };
    if major == 2 {
        return Ok(normalized);
    }

    let old = literals(&mut original);
    // `suffixes[k]` è il letterale `old[index[k]]`.
    let mut suffixes = Vec::new();
    let mut index = Vec::new();
    for (i, e) in old.iter().enumerate() {
        if let ExprKind::Quantity { unit, .. } = &e.kind
            && (unit == "mm" || unit == "deg")
            && normalized[e.span.start..e.span.end].ends_with(unit.as_str())
        {
            suffixes.push(Suffix {
                start: e.span.start,
                end: e.span.end,
                len: unit.len(),
            });
            index.push(i);
        }
    }
    let mut order: Vec<usize> = (0..suffixes.len()).collect();
    order.sort_by_key(|&k| suffixes[k].start);
    let suffixes: Vec<Suffix> = order
        .iter()
        .map(|&k| {
            let s = &suffixes[k];
            Suffix {
                start: s.start,
                end: s.end,
                len: s.len,
            }
        })
        .collect();
    let index: Vec<usize> = order.iter().map(|&k| index[k]).collect();

    let mut want = original.clone();
    if let Some(v) = &mut want.version {
        (v.0, v.1) = (2, 0);
    }
    let want = canonical(want);
    let items: Vec<(usize, usize)> = original
        .items
        .iter()
        .map(|it| (it.span.start, it.span.end))
        .collect();

    let mut keep: HashSet<usize> = HashSet::new();
    loop {
        let (text, _) = rewrite(&normalized, (vspan.start, vspan.end), &suffixes, &keep);
        let new_sf = SourceFile::new(file_name, &text);
        let new = parse(&new_sf);
        let mut module = new.module;
        let inferred = infer_alone(&new_sf, &module);
        let fresh = literals(&mut module);
        if fresh.len() != old.len() {
            return Err(not_migratable(
                &sf,
                0,
                "literal count changed",
                KEEP_SUFFIXES,
            ));
        }
        let key = |e: &Expr| (e.span.start, e.span.end);

        let before = keep.len();
        // Intervalli (nel testo originale) in cui rimettere tutti i suffissi.
        let mut restore: Vec<(usize, usize)> = Vec::new();
        let item_of = |p: usize| items.iter().copied().find(|r| r.0 <= p && p < r.1);
        for (i, (o, n)) in old.iter().zip(&fresh).enumerate() {
            let got = inferred.literals.get(&key(n)).copied();
            let k = index.iter().position(|&x| x == i);
            match (&o.kind, k) {
                (ExprKind::Quantity { unit, .. }, Some(k)) => {
                    if !keep.contains(&k) && got != Some(unit.as_str()) {
                        keep.insert(k);
                    }
                }
                (ExprKind::Int(0), _) => {}
                _ => {
                    // Un numero che era puro non deve diventare una grandezza.
                    if got.is_some() {
                        restore.extend(item_of(o.span.start));
                    }
                }
            }
        }
        // Un `* 1mm` o un conflitto nel testo nuovo: rimetti i suffissi di quell'elemento.
        let unwanted = inferred.wraps.keys().map(|k| k.0).chain(
            inferred
                .diagnostics
                .iter()
                .map(|d| d.span.start.offset as usize),
        );
        for pos in unwanted {
            let new_item = module
                .items
                .iter()
                .position(|it| it.span.start <= pos && pos < it.span.end);
            restore.extend(new_item.and_then(|i| items.get(i).copied()));
        }
        if keep.len() == before {
            for (k, s) in suffixes.iter().enumerate() {
                if restore.iter().any(|r| r.0 <= s.start && s.end <= r.1) {
                    keep.insert(k);
                }
            }
        }
        if keep.len() > before {
            continue;
        }
        if !restore.is_empty() || !inferred.wraps.is_empty() || !inferred.diagnostics.is_empty() {
            if keep.len() < suffixes.len() {
                keep.extend(0..suffixes.len());
                continue;
            }
            let at = restore.first().map_or(0, |r| r.0);
            return Err(not_migratable(
                &sf,
                at,
                "a number would change meaning",
                KEEP_SUFFIXES,
            ));
        }
        units::apply(&mut module, &inferred);
        if canonical(module) != want {
            return Err(not_migratable(
                &sf,
                0,
                "the program would change",
                KEEP_SUFFIXES,
            ));
        }
        return Ok(crate::migrate_sugar::shorten(file_name, text));
    }
}
