// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Eseguibile standalone per test e benchmark del worker `sloth-engine`.

use std::process::ExitCode;

fn main() -> ExitCode {
    match sloth_engine::run_stdio() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("sloth-engine: {e}");
            ExitCode::FAILURE
        }
    }
}
