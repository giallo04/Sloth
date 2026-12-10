// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Configurazione e validazione dei limiti di esecuzione (`[limits]` e `--limit`, M-20).

use sloth_eval::EvalOptions;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitsConfig {
    pub max_steps: usize,
    pub max_loop_iterations: usize,
    pub max_triangles: usize,
    pub max_cells: usize,
    pub timeout_ms: Option<u64>,
}

impl Default for LimitsConfig {
    fn default() -> Self {
        Self {
            max_steps: 20_000_000,
            max_loop_iterations: 2_000_000,
            max_triangles: 1_000_000,
            max_cells: 8_000_000,
            timeout_ms: None,
        }
    }
}

impl LimitsConfig {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, key: &str, raw_val: &str) -> Result<(), String> {
        let k = key.trim();
        let v = raw_val.trim().trim_matches('"');
        match k {
            "max_steps" => {
                let n = v
                    .parse::<usize>()
                    .map_err(|_| format!("invalid integer `{v}` for limit `max_steps`"))?;
                if n == 0 {
                    return Err("limit `max_steps` must be greater than 0".to_string());
                }
                self.max_steps = n;
                Ok(())
            }
            "max_loop_iterations" => {
                let n = v.parse::<usize>().map_err(|_| {
                    format!("invalid integer `{v}` for limit `max_loop_iterations`")
                })?;
                if n == 0 {
                    return Err("limit `max_loop_iterations` must be greater than 0".to_string());
                }
                self.max_loop_iterations = n;
                Ok(())
            }
            "max_triangles" => {
                let n = v
                    .parse::<usize>()
                    .map_err(|_| format!("invalid integer `{v}` for limit `max_triangles`"))?;
                if n == 0 {
                    return Err("limit `max_triangles` must be greater than 0".to_string());
                }
                self.max_triangles = n;
                Ok(())
            }
            "max_cells" => {
                let n = v
                    .parse::<usize>()
                    .map_err(|_| format!("invalid integer `{v}` for limit `max_cells`"))?;
                if n == 0 {
                    return Err("limit `max_cells` must be greater than 0".to_string());
                }
                self.max_cells = n;
                Ok(())
            }
            "timeout_ms" => {
                let ms_str = v.strip_suffix("ms").unwrap_or(v).trim();
                let n = ms_str
                    .parse::<u64>()
                    .map_err(|_| format!("invalid duration `{v}` for limit `timeout_ms`"))?;
                if n == 0 {
                    return Err("limit `timeout_ms` must be greater than 0".to_string());
                }
                self.timeout_ms = Some(n);
                Ok(())
            }
            other => Err(format!(
                "unknown limit `{other}` (expected max_steps|max_loop_iterations|max_triangles|max_cells|timeout_ms)"
            )),
        }
    }

    pub fn apply_to_eval(&self, opts: &mut EvalOptions) {
        opts.max_steps = self.max_steps;
        opts.max_loop_iterations = self.max_loop_iterations;
        opts.timeout_ms = self.timeout_ms;
        opts.max_triangles = self.max_triangles;
        opts.max_cells = self.max_cells;
    }
}

#[cfg(test)]
mod max_cells_tests {
    use super::*;

    #[test]
    fn max_cells_default_is_200_cubed() {
        assert_eq!(LimitsConfig::new().max_cells, 8_000_000);
        assert_eq!(EvalOptions::default().max_cells, 8_000_000);
    }

    #[test]
    fn max_cells_set_accepts_positive_integer() {
        let mut l = LimitsConfig::new();
        l.set("max_cells", "1000").unwrap();
        assert_eq!(l.max_cells, 1000);
    }

    #[test]
    fn max_cells_set_rejects_zero_and_garbage() {
        let mut l = LimitsConfig::new();
        assert!(l.set("max_cells", "0").unwrap_err().contains("max_cells"));
        assert!(l.set("max_cells", "abc").unwrap_err().contains("max_cells"));
        assert_eq!(l.max_cells, 8_000_000);
    }

    #[test]
    fn max_cells_reaches_eval_options() {
        let mut l = LimitsConfig::new();
        l.set("max_cells", "123").unwrap();
        let mut o = EvalOptions::default();
        l.apply_to_eval(&mut o);
        assert_eq!(o.max_cells, 123);
    }

    #[test]
    fn unknown_limit_message_lists_max_cells() {
        let e = LimitsConfig::new().set("nope", "1").unwrap_err();
        assert!(e.contains("max_cells"));
    }
}
