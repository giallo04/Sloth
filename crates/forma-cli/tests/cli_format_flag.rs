//! `--format json` su `fmt`, `estimate`, `preview`: gli errori CLI escono come diagnostici.

use std::process::Command;

fn forma(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_forma"))
        .args(args)
        .output()
        .expect("forma non eseguibile")
}

fn all_output(o: &std::process::Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

#[test]
fn missing_file_is_json_diagnostic_for_fmt_estimate_preview() {
    for cmd in ["fmt", "estimate", "preview"] {
        let o = forma(&[cmd, "non_esiste_xyz.forma", "--format", "json"]);
        assert_eq!(o.status.code(), Some(4), "{cmd}: {}", all_output(&o));
        let s = all_output(&o);
        assert!(s.contains("E7002"), "{cmd}: manca E7002 in {s}");
        assert!(s.contains("\"code\""), "{cmd}: non e' JSON: {s}");
    }
}

#[test]
fn bad_format_value_is_rejected() {
    for cmd in ["fmt", "estimate", "preview"] {
        let o = forma(&[cmd, "x.forma", "--format", "yaml"]);
        assert_eq!(o.status.code(), Some(2), "{cmd}: {}", all_output(&o));
    }
}
#[test]
fn help_mentions_format_flag() {
    for cmd in ["fmt", "estimate", "preview"] {
        let o = forma(&[cmd, "--help"]);
        let s = all_output(&o);
        assert!(s.contains("--format"), "{cmd}: help senza --format: {s}");
    }
}