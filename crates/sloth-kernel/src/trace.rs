// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Timer RAII per profilare le fasi della pipeline (attivo solo con `SLOTH_TRACE=1`).
//!
//! ```ignore
//! let _p = sloth_kernel::trace::Phase::new("kernel.evaluate");
//! ```

use std::time::Instant;

pub struct Phase(&'static str, Instant);

impl Phase {
    pub fn new(name: &'static str) -> Self {
        Self(name, Instant::now())
    }
}

impl Drop for Phase {
    fn drop(&mut self) {
        if std::env::var_os("SLOTH_TRACE").is_some() {
            eprintln!("[trace] {:<20} {:?}", self.0, self.1.elapsed());
        }
    }
}
