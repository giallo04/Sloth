// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

use serde_json::json;
use sloth_engine::pool::WorkerPool;
use std::path::PathBuf;
use std::time::Duration;

fn worker_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sloth-engine"))
}

#[test]
fn pool_recovers_after_worker_is_killed() {
    let pool = WorkerPool::new(worker_bin(), vec![]);

    let ping1 = pool.call_build("ping", json!({}), Duration::from_secs(10));
    assert!(ping1.is_ok(), "first ping failed: {:?}", ping1);
    let pid1 = ping1.unwrap()["pid"].as_u64().unwrap();

    // Simulate abrupt kill / cancel of active build worker.
    pool.cancel_build();

    let ping2 = pool.call_build("ping", json!({}), Duration::from_secs(10));
    assert!(
        ping2.is_ok(),
        "pool did not recover after kill: {:?}",
        ping2
    );
    let pid2 = ping2.unwrap()["pid"].as_u64().unwrap();
    assert_ne!(pid1, pid2, "expected a fresh worker process after kill");
}

#[test]
fn check_and_build_lanes_work_independently() {
    let pool = WorkerPool::new(worker_bin(), vec![]);
    let src = "sloth 1.2;\npart Box() { box(size: [10mm, 10mm, 10mm]) }\n";

    let check_res = pool
        .call_check(
            "check",
            json!({
                "path": "box.sloth",
                "rev": 1,
                "buffers": { "box.sloth": src }
            }),
        )
        .expect("check failed");
    assert_eq!(check_res["errors"].as_u64(), Some(0));

    let out_dir = std::env::temp_dir().join("sloth-engine-pool-test");
    let build_res = pool
        .call_build(
            "build",
            json!({
                "path": "box.sloth",
                "rev": 2,
                "source": src,
                "out_dir": out_dir.to_string_lossy(),
                "options": { "exports": ["stl"] }
            }),
            Duration::from_secs(30),
        )
        .expect("build failed");
    assert_eq!(build_res["errors"].as_u64(), Some(0));
    assert_eq!(build_res["wasm_compile_count"].as_u64(), Some(1));
}
