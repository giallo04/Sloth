//! Fixture `tests/diag/<code>/bad.forma` per i codici oltre `E1xxx` (quelli `E1` li esegue
//! il test del lexer). Rigenera gli `expected.json` con `UPDATE_EXPECT=1`.

use forma_core::{BuildOptions, build_source, check_source};
use forma_diag::Report;

#[test]
fn diag_fixtures_beyond_lexer() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/diag");
    let mut dirs: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    dirs.sort();
    let mut n = 0;
    for dir in dirs {
        let code = dir.file_name().unwrap().to_str().unwrap().to_string();
        if code.starts_with("E1") {
            continue;
        }
        let text = std::fs::read_to_string(dir.join("bad.forma")).unwrap();
        let full = format!("FRM-{code}");
        let out = build_source("bad.forma", &text, &BuildOptions::default());
        let d = out.diagnostic_report.diagnostics.clone();
        assert!(
            d.iter().any(|x| x.code == full),
            "{code}: codice non emesso"
        );
        assert!(
            d.iter().all(|x| !x.help.is_empty()),
            "{code}: help vuoto (NFR-08)"
        );
        let json = serde_json::to_string_pretty(&Report::new(d.clone())).unwrap() + "\n";
        let exp = dir.join("expected.json");
        if std::env::var("UPDATE_EXPECT").is_ok() {
            std::fs::write(&exp, &json).unwrap();
        }
        assert_eq!(
            std::fs::read_to_string(&exp).unwrap(),
            json,
            "{code}: expected.json diverso"
        );
        if d.iter().any(|x| !x.fixes.is_empty()) {
            let fixed = check_source("bad.forma", &text, true, false)
                .fixed_source
                .expect("fixed_source");
            let after = build_source("bad.forma", &fixed, &BuildOptions::default());
            assert!(
                after
                    .diagnostic_report
                    .diagnostics
                    .iter()
                    .all(|x| x.code != full),
                "{code}: il fix non rimuove il codice"
            );
        }
        n += 1;
    }
    assert!(n >= 6, "fixture eseguite: {n}");
}
