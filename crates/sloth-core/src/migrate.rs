// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! `sloth fmt --migrate` (US-02 AC-08): porta un file 1.x a `sloth 2.0;` togliendo i suffissi
//! `mm` e `deg` che l'inferenza sa ricostruire. Modifica solo il testo dei suffissi e
//! dell'intestazione: commenti e impaginazione restano.
//!
//! Il file è analizzato da solo (RFC A1, regola 5): ciò che dipende da un `use` resta col suffisso.

use sloth_diag::{Diagnostic, Report, SourceFile, Span as DiagSpan};
use sloth_syntax::ast::{Expr, ExprKind, Module};
use sloth_syntax::{format_module, normalize_source, parse};
use sloth_typeck::units::{self, FileDialect, Inferred};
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

fn not_migratable(sf: &SourceFile, at: usize, why: &str) -> Report {
    let span: DiagSpan = sf.span(at as u32, at as u32);
    Report::new(vec![Diagnostic::new(
        "E2007",
        format!(
            "line {}: cannot migrate automatically ({why})",
            span.start.line
        ),
        span,
    )])
}

/// Restituisce il sorgente migrato. Un file già 2.0 torna invariato.
pub fn migrate_source(file_name: &str, raw_source: &str) -> Result<String, Report> {
    let normalized = normalize_source(raw_source);
    let sf = SourceFile::new(file_name, &normalized);
    let parsed = parse(&sf);
    let report = Report::new(parsed.diagnostics);
    if report.summary.errors > 0 {
        return Err(report);
    }
    let mut original = parsed.module;
    let Some((major, _, vspan)) = original.version else {
        return Err(not_migratable(&sf, 0, "missing `sloth` header"));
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
            return Err(not_migratable(&sf, 0, "literal count changed"));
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
            return Err(not_migratable(&sf, at, "a number would change meaning"));
        }
        units::apply(&mut module, &inferred);
        if canonical(module) != want {
            return Err(not_migratable(&sf, 0, "the program would change"));
        }
        return Ok(crate::migrate_sugar::shorten(file_name, text));
    }
}
