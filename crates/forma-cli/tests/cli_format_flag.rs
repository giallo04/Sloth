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
#[test]
fn write_failure_is_e7003_json() {
    let dir = std::env::temp_dir().join(format!("forma_e7003_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = dir.join("a.forma");
    std::fs::write(
        &src,
        "forma 1.2;\n\npart A {\n    box([10mm, 10mm, 5mm])\n}\n",
    )
    .unwrap();
    let blocker = dir.join("not_a_dir");
    std::fs::write(&blocker, "x").unwrap();
    let o = forma(&[
        "preview",
        src.to_str().unwrap(),
        "--out",
        blocker.to_str().unwrap(),
        "--format",
        "json",
    ]);
    let s = all_output(&o);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(o.status.code(), Some(4), "{s}");
    assert!(s.contains("E7003"), "manca E7003: {s}");
    assert!(s.contains("\"code\""), "non e' JSON: {s}");
}
