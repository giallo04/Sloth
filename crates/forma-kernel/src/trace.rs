//! Timer RAII per profilare le fasi della pipeline (attivo solo con `FORMA_TRACE=1`).
//!
//! ```ignore
//! let _p = forma_kernel::trace::Phase::new("kernel.evaluate");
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
        if std::env::var_os("FORMA_TRACE").is_some() {
            eprintln!("[trace] {:<20} {:?}", self.0, self.1.elapsed());
        }
    }
}
