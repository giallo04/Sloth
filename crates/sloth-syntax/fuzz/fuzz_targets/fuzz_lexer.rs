// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

#![no_main]
//! Fuzz target per `sloth_syntax::lex` (M-02).
//!
//! Replica e amplia le invarianti del test deterministico `fuzz_no_panic`:
//! nessun panic, span validi (byte, char boundary, monotoni), `Eof` finale,
//! `help` non vuoto su ogni diagnostico (NFR-08), edit dei fix validi,
//! applicazione dei fix + relex senza panic.

use sloth_diag::{apply_machine_fixes, SourceFile};
use sloth_syntax::{lex, normalize_source, TokenKind};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // SourceFile richiede UTF-8 valido (il loader S1 fa la stessa assunzione).
    // Input non UTF-8 è competenza di un target separato sul loader: skip.
    let Ok(s) = std::str::from_utf8(data) else {
        return;
    };

    // Rispecchia la produzione: normalizza (BOM via, CRLF -> LF) poi lexa.
    let f = SourceFile::new("f.sloth", normalize_source(s));
    let src: &str = &f.text;
    let n = src.len();
    let out = lex(&f);

    // --- Invarianti sui token ------------------------------------------------
    let mut last_end: u32 = 0;
    for t in &out.tokens {
        assert!(t.start <= t.end, "token start > end: {t:?}");
        assert!(
            (t.end as usize) <= n,
            "token end ({}) > src.len() ({}): {t:?}",
            t.end,
            n
        );
        assert!(
            src.is_char_boundary(t.start as usize),
            "token start non su char boundary: {t:?}"
        );
        assert!(
            src.is_char_boundary(t.end as usize),
            "token end non su char boundary: {t:?}"
        );
        assert!(
            t.start >= last_end,
            "token non monotoni: {:?} dopo end {last_end}",
            t
        );
        last_end = t.end;
    }

    // Deve esserci esattamente un `Eof` in coda, con start == end == len.
    let eof = out
        .tokens
        .last()
        .expect("il lexer deve emettere almeno `Eof`");
    assert_eq!(eof.kind, TokenKind::Eof, "ultimo token deve essere Eof");
    assert_eq!(eof.start as usize, n, "Eof.start != src.len()");
    assert_eq!(eof.end as usize, n, "Eof.end != src.len()");

    // --- Invarianti sui diagnostici (NFR-08: help non vuoto) ----------------
    for d in &out.diagnostics {
        assert!(
            d.span.start.offset <= d.span.end.offset,
            "diag start > end: {d:?}"
        );
        assert!(
            (d.span.end.offset as usize) <= n,
            "diag end ({}) > src.len() ({}): {d:?}",
            d.span.end.offset,
            n
        );
        assert!(
            src.is_char_boundary(d.span.start.offset as usize),
            "diag start non su char boundary: {d:?}"
        );
        assert!(
            src.is_char_boundary(d.span.end.offset as usize),
            "diag end non su char boundary: {d:?}"
        );
        assert!(
            !d.help.is_empty(),
            "help vuoto per {} (NFR-08): {d:?}",
            d.code
        );
        for fx in &d.fixes {
            for e in &fx.edits {
                assert!(e.start.offset <= e.end.offset, "edit start > end: {e:?}");
                assert!(
                    (e.end.offset as usize) <= n,
                    "edit end ({}) > src.len() ({}): {e:?}",
                    e.end.offset,
                    n
                );
                assert!(
                    src.is_char_boundary(e.start.offset as usize),
                    "edit start non su char boundary: {e:?}"
                );
                assert!(
                    src.is_char_boundary(e.end.offset as usize),
                    "edit end non su char boundary: {e:?}"
                );
            }
        }
    }

    // --- I fix machine devono applicarsi puliti e produrre input relexabile --
    let fixed = apply_machine_fixes("f.sloth", src, &out.diagnostics);
    // Nessun panic qui: `lex` è lineare, terminazione garantita.
    let _ = lex(&SourceFile::new("f.sloth", fixed));
});