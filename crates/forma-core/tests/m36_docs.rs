//! M-36 phase 14: every registered builtin has an example that passes `check`.

use forma_builtins::REGISTRY;
use forma_builtins::docs::{NO_CHECK, example_source};
use forma_core::check_source;

#[test]
fn m36_registry_examples_compile() {
    let dir = std::env::temp_dir().join("forma_examples");
    let mut failures = Vec::new();
    for sig in REGISTRY {
        if NO_CHECK.contains(&sig.name) {
            continue;
        }
        let name = format!("example_{}.forma", sig.name);
        let src = example_source(sig);
        let out = check_source(&name, &src, false, false);
        if out.exit_code != 0 {
            let _ = std::fs::create_dir_all(&dir);
            let path = dir.join(&name);
            let _ = std::fs::write(&path, &src);
            failures.push(format!(
                "{} (exit {}): {}\n    forma check \"{}\"",
                sig.name,
                out.exit_code,
                sig.example(),
                path.display()
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} example(s) failed:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
