// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Collegamento tra `sloth-analysis` e la pipeline: soglie di processo (Â§11.1), override
//! `sloth.toml [dfam]` (Â§12, Â§14.4) e conversione dei rilievi in `Diagnostic` `SLO-P*`.

use serde_json::json;
use sloth_analysis::{DfamParams, Finding, Level};
use sloth_diag::{Diagnostic, Severity, SourceFile};
use std::collections::BTreeMap;

/// Severità configurabile di una regola (`off|info|warning|error`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DfamSeverity {
    Off,
    Info,
    Warning,
    Error,
}

impl DfamSeverity {
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "off" => Some(Self::Off),
            "info" => Some(Self::Info),
            "warning" => Some(Self::Warning),
            "error" => Some(Self::Error),
            _ => None,
        }
    }
}

/// Sezione `[dfam]` di `sloth.toml`: codice (`"P0004"`, anche `"SLO-P0004"` o `"FRM-P0004"`) → severità.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DfamConfig {
    overrides: BTreeMap<String, DfamSeverity>,
    lenient: bool,
    max_colors: Option<u32>,
}

impl DfamConfig {
    pub fn new() -> Self {
        Self::default()
    }

    /// Imposta una regola. Ritorna `Err` con il messaggio da riportare come E8xxx se il codice
    /// non è `P0001`–`P0011` o il valore non è valido.
    pub fn set(&mut self, code: &str, value: &str) -> Result<(), String> {
        let code = code.trim();
        if code == "max_colors" {
            let n: u32 = value.trim().parse().map_err(|_| {
                format!("invalid value `{value}` for `max_colors` (expected an integer >= 1)")
            })?;
            if n == 0 {
                return Err("invalid value `0` for `max_colors` (expected an integer >= 1)".into());
            }
            self.max_colors = Some(n);
            return Ok(());
        }
        // D-14: `sloth.toml` e `--dfam` accettano `SLO-` e l'alias `FRM-`.
        let code = sloth_diag::bare_code(code);
        let known = (1..=11).any(|n| code == format!("P{n:04}"));
        if !known {
            return Err(format!("unknown DFAM rule `{code}` in [dfam]"));
        }
        let sev = DfamSeverity::parse(value).ok_or_else(|| {
            format!("invalid severity `{value}` for `{code}` (expected off|info|warning|error)")
        })?;
        self.overrides.insert(code.to_string(), sev);
        Ok(())
    }

    /// Soglia `max_colors` (P0011) impostata da `sloth.toml [dfam]` o `--dfam max_colors=N`.
    pub fn max_colors(&self) -> Option<u32> {
        self.max_colors
    }

    pub fn get(&self, code: &str) -> Option<DfamSeverity> {
        self.overrides.get(code).copied()
    }

    /// Modalita' permissiva: i rilievi che di default sono errori diventano avvisi.
    /// Un override esplicito (`set`) ha sempre la precedenza.
    pub fn set_lenient(&mut self, on: bool) {
        self.lenient = on;
    }

    pub fn is_lenient(&self) -> bool {
        self.lenient
    }
}

/// Stampanti built-in (§11.1): volume di stampa X×Y×Z in mm.
fn build_volume(printer: &str) -> Option<[f64; 3]> {
    Some(match printer {
        "bambu-a1-mini" => [180.0, 180.0, 180.0],
        "bambu-a1" | "bambu-p1p" | "bambu-p1s" | "bambu-p2s" | "bambu-x1c" | "bambu-x1e"
        | "generic-256" => [256.0, 256.0, 256.0],
        "bambu-h2d" | "bambu-h2c" => [300.0, 320.0, 325.0],
        "generic-220" => [220.0, 220.0, 250.0],
        _ => return None,
    })
}

/// Materiali built-in (Â§11.1): `(overhang in gradi, max_bridge in mm)`.
fn material_limits(material: &str) -> Option<(f64, f64)> {
    Some(match material {
        "pla" => (45.0, 10.0),
        "petg" | "abs" | "asa" => (40.0, 8.0),
        "tpu" => (35.0, 5.0),
        "generic" => (45.0, 8.0),
        _ => return None,
    })
}

/// Soglie di analisi dal processo del sorgente. Profili sconosciuti ricadono su
/// `generic-256` / `generic`: la loro validazione (E8xxx) spetta alla configurazione, non qui.
/// Le impostazioni `print { … }` (§7.8) sovrascrivono poi i campi interessati.
pub fn params_for(printer: &str, material: &str, nozzle: f64) -> DfamParams {
    let bv = build_volume(printer).unwrap_or([256.0, 256.0, 256.0]);
    let (overhang, bridge) = material_limits(material).unwrap_or((45.0, 8.0));
    DfamParams::new(bv, nozzle, overhang, bridge)
}

/// Converte i rilievi di una `part` in diagnostici, applicando gli override `[dfam]`.
/// Le regole impostate a `off` vengono scartate.
/// Converte i rilievi in diagnostici, fondendo quelli con lo stesso codice nella stessa
/// parte (regioni simili ripetute): un solo diagnostico con `count`, area totale nel
/// messaggio ed elenco `regions` in `data`. Un gruppo di uno resta invariato.
pub fn findings_to_diagnostics(
    sf: &SourceFile,
    part: &str,
    findings: &[Finding],
    cfg: &DfamConfig,
) -> Vec<Diagnostic> {
    let raw = findings_to_diagnostics_raw(sf, part, findings, cfg);
    let mut groups: Vec<(String, Vec<Diagnostic>)> = Vec::new();
    for d in raw {
        let key = d.code.to_string();
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, v)) => v.push(d),
            None => groups.push((key, vec![d])),
        }
    }
    let mut out = Vec::new();
    for (_, mut v) in groups {
        if v.len() == 1 {
            out.push(v.remove(0));
            continue;
        }
        let n = v.len();
        let total: f64 = v
            .iter()
            .filter_map(|d| d.data["region"]["area_mm2"].as_f64())
            .sum();
        let regions: Vec<_> = v.iter().map(|d| d.data["region"].clone()).collect();
        let mut first = v.remove(0);
        first.message = format!(
            "{} (and {} more similar regions, {:.1} mm\u{b2} in total)",
            first.message,
            n - 1,
            total
        );
        first.data["count"] = json!(n);
        first.data["regions"] = json!(regions);
        out.push(first);
    }
    out
}

fn findings_to_diagnostics_raw(
    sf: &SourceFile,
    part: &str,
    findings: &[Finding],
    cfg: &DfamConfig,
) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for f in findings {
        let severity = match cfg.get(f.code) {
            Some(DfamSeverity::Off) => continue,
            Some(DfamSeverity::Info) => Severity::Info,
            Some(DfamSeverity::Warning) => Severity::Warning,
            Some(DfamSeverity::Error) => Severity::Error,
            None => match f.level {
                Level::Error if cfg.is_lenient() => Severity::Warning,
                Level::Error => Severity::Error,
                Level::Warning => Severity::Warning,
            },
        };
        let mut d = Diagnostic::new(f.code, format!("`{part}`: {}", f.message), sf.span(0, 0))
            .with_help(f.help.clone())
            .with_data(json!({
                "part": part,
                "region": {
                    "bbox_min": f.region.min,
                    "bbox_max": f.region.max,
                    "area_mm2": f.region.area_mm2,
                },
                "measured": f.measured,
                "threshold": f.threshold,
            }));
        // `Diagnostic::new` deduce `Warning` da ogni codice `P`: la severità reale va impostata qui.
        d.severity = severity;
        out.push(d);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use sloth_analysis::Region;

    fn finding(code: &'static str, level: Level) -> Finding {
        Finding::new(
            code,
            level,
            "msg".into(),
            "hint".into(),
            Region {
                min: [0.0; 3],
                max: [1.0; 3],
                area_mm2: 5.0,
            },
            2.0,
            1.0,
        )
    }

    #[test]
    fn params_follow_builtin_tables() {
        let p = params_for("bambu-a1-mini", "petg", 0.4);
        assert_eq!(p.build_volume, [180.0, 180.0, 180.0]);
        assert_eq!((p.overhang_deg, p.max_bridge), (40.0, 8.0));
        assert!((p.min_wall - 0.8).abs() < 1e-12 && (p.min_gap - 0.4).abs() < 1e-12);
        let q = params_for("bambu-h2d", "tpu", 0.6);
        assert_eq!(q.build_volume, [300.0, 320.0, 325.0]);
        assert_eq!((q.overhang_deg, q.max_bridge), (35.0, 5.0));
        // profilo sconosciuto: ricade su generic-256 / generic
        let r = params_for("nope", "nope", 0.4);
        assert_eq!(r.build_volume, [256.0, 256.0, 256.0]);
        assert_eq!((r.overhang_deg, r.max_bridge), (45.0, 8.0));
    }

    #[test]
    fn every_known_printer_has_a_build_volume() {
        for p in sloth_eval::KNOWN_PRINTERS {
            assert!(build_volume(p).is_some(), "{p}: manca in build_volume");
        }
    }

    #[test]
    fn config_validates_codes_and_values() {
        let mut c = DfamConfig::new();
        assert!(c.set("P0004", "error").is_ok());
        assert!(c.set("SLO-P0002", "OFF").is_ok());
        assert!(c.set("FRM-P0002", "off").is_ok());
        assert!(c.set("P0012", "error").is_err());
        assert!(c.set("P0001", "fatal").is_err());
        assert_eq!(c.get("P0004"), Some(DfamSeverity::Error));
        assert_eq!(c.get("P0002"), Some(DfamSeverity::Off));
        assert_eq!(c.get("P0003"), None);
    }

    #[test]
    fn conversion_sets_severity_overrides_and_data() {
        let sf = SourceFile::new("a.sloth", "x");
        let fs = [
            finding("P0001", Level::Error),
            finding("P0002", Level::Warning),
            finding("P0004", Level::Warning),
            finding("P0009", Level::Warning),
        ];
        let mut cfg = DfamConfig::new();
        cfg.set("P0004", "error").unwrap();
        cfg.set("P0009", "off").unwrap();
        cfg.set("P0002", "info").unwrap();
        let d = findings_to_diagnostics(&sf, "Box", &fs, &cfg);
        let sev: Vec<_> = d.iter().map(|x| (x.code.as_str(), x.severity)).collect();
        assert_eq!(
            sev,
            vec![
                ("SLO-P0001", Severity::Error),
                ("SLO-P0002", Severity::Info),
                ("SLO-P0004", Severity::Error),
            ]
        );
        assert!(d[0].message.starts_with("`Box`: "));
        assert_eq!(d[0].help, "hint");
        assert_eq!(d[0].data["part"], "Box");
        assert_eq!(d[0].data["region"]["area_mm2"], 5.0);
        assert_eq!(d[0].data["measured"], 2.0);
    }

    #[test]
    fn same_code_findings_are_merged_per_part() {
        let sf = SourceFile::new("a.sloth", "x");
        let fs = [
            finding("P0004", Level::Warning),
            finding("P0004", Level::Warning),
            finding("P0002", Level::Warning),
        ];
        let d = findings_to_diagnostics(&sf, "Lid", &fs, &DfamConfig::new());
        assert_eq!(d.len(), 2);
        let p4 = d.iter().find(|x| x.code.as_str() == "SLO-P0004").unwrap();
        assert_eq!(p4.data["count"], 2);
        assert_eq!(p4.data["regions"].as_array().unwrap().len(), 2);
        assert!(
            p4.message.contains("1 more similar regions"),
            "{}",
            p4.message
        );
        let p2 = d.iter().find(|x| x.code.as_str() == "SLO-P0002").unwrap();
        assert!(p2.data.get("count").is_none());
    }

    fn lenient_severities(cfg: &DfamConfig) -> Vec<(String, Severity)> {
        let sf = SourceFile::new("a.sloth", "x");
        let fs = [
            finding("P0002", Level::Warning),
            finding("P0008", Level::Error),
            finding("P0009", Level::Warning),
        ];
        findings_to_diagnostics(&sf, "T", &fs, cfg)
            .iter()
            .map(|x| (x.code.to_string(), x.severity))
            .collect()
    }

    #[test]
    fn lenient_demotes_errors_and_keeps_warnings() {
        let mut cfg = DfamConfig::new();
        cfg.set_lenient(true);
        assert_eq!(
            lenient_severities(&cfg),
            vec![
                ("SLO-P0002".to_string(), Severity::Warning),
                ("SLO-P0008".to_string(), Severity::Warning),
                ("SLO-P0009".to_string(), Severity::Warning),
            ]
        );
    }

    #[test]
    fn not_lenient_keeps_default_errors() {
        let cfg = DfamConfig::new();
        let sev = lenient_severities(&cfg);
        assert_eq!(sev[1], ("SLO-P0008".to_string(), Severity::Error));
    }

    #[test]
    fn explicit_override_beats_lenient() {
        let mut cfg = DfamConfig::new();
        cfg.set_lenient(true);
        cfg.set("P0008", "error").unwrap();
        cfg.set("P0009", "off").unwrap();
        cfg.set("P0002", "info").unwrap();
        assert_eq!(
            lenient_severities(&cfg),
            vec![
                ("SLO-P0002".to_string(), Severity::Info),
                ("SLO-P0008".to_string(), Severity::Error),
            ]
        );
    }

    #[test]
    fn default_levels_without_overrides() {
        let sf = SourceFile::new("a.sloth", "x");
        let d = findings_to_diagnostics(
            &sf,
            "P",
            &[
                finding("P0008", Level::Error),
                finding("P0003", Level::Warning),
            ],
            &DfamConfig::new(),
        );
        assert_eq!(d[0].severity, Severity::Error);
        assert_eq!(d[1].severity, Severity::Warning);
    }

    #[test]
    fn max_colors_is_a_numeric_setting_not_a_severity() {
        let mut cfg = DfamConfig::new();
        assert_eq!(cfg.max_colors(), None);
        cfg.set("max_colors", "4").unwrap();
        assert_eq!(cfg.max_colors(), Some(4));
        assert!(cfg.set("max_colors", "0").is_err());
        assert!(cfg.set("max_colors", "many").is_err());
        assert_eq!(cfg.max_colors(), Some(4));
    }
}
