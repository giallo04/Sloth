//! Configurazione e validazione dei limiti di esecuzione (`[limits]` e `--limit`, M-20).

use forma_eval::EvalOptions;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitsConfig {
    pub max_steps: usize,
    pub max_loop_iterations: usize,
    pub max_triangles: usize,
    pub timeout_ms: Option<u64>,
}

impl Default for LimitsConfig {
    fn default() -> Self {
        Self {
            max_steps: 20_000_000,
            max_loop_iterations: 2_000_000,
            max_triangles: 1_000_000,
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
                "unknown limit `{other}` (expected max_steps|max_loop_iterations|max_triangles|timeout_ms)"
            )),
        }
    }

    pub fn apply_to_eval(&self, opts: &mut EvalOptions) {
        opts.max_steps = self.max_steps;
        opts.max_loop_iterations = self.max_loop_iterations;
        opts.timeout_ms = self.timeout_ms;
        opts.max_triangles = self.max_triangles;
    }
}
