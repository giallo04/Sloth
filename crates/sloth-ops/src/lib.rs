// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Operazioni condivise tra `sloth-cli` e `sloth-engine` (estratte per M1).
//!
//! Deriva parole chiave, builtin, unità e schema opzioni direttamente dai crate del motore
//! per evitare qualsiasi duplicazione nel frontend.

use serde_json::{Value, json};
use sloth_builtins::docs::signature;
use sloth_builtins::{REGISTRY, Sig};
use sloth_core::migrate::migrate_source;
use sloth_core::{BuildOptions, KernelChoice, format_source};
use sloth_diag::{Diagnostic, Lang, SourceFile};
use sloth_protocol::{BuildOptionsDto, BuiltinMeta, BuiltinParamMeta, LanguageMetadata, UnitMeta};
use sloth_syntax::token::{KEYWORDS, RESERVED};
use sloth_syntax::{TokenKind, lex, normalize_source};
use sloth_units::UNITS;

/// Schema unico delle opzioni di build mostrato nell'UI (derivato da `sloth-serve/src/options.rs`).
pub fn option_schema_json() -> Value {
    json!({
        "groups": [
            {
                "title": "Build",
                "fields": [
                    { "key": "jobs", "label": "Parallel jobs", "help": "0 uses the compiler default.", "type": "number", "default": 0, "min": 0, "max": 256 },
                    { "key": "kernel", "label": "Geometry kernel", "help": "`auto` is Manifold.", "type": "enum", "default": "auto", "values": ["auto", "manifold"] },
                    { "key": "lang", "label": "Message language", "help": "`auto` follows system language.", "type": "enum", "default": "auto", "values": ["auto", "en", "it"] },
                    { "key": "timeout_s", "label": "Time limit", "help": "The studio stops a build that runs longer.", "type": "number", "default": 120, "min": 5, "max": 900, "unit": "s" }
                ]
            },
            {
                "title": "Printability",
                "fields": [
                    { "key": "lenient", "label": "Lenient export", "help": "Permissive export (--lenient).", "type": "bool", "default": false },
                    { "key": "deny_warnings", "label": "Warnings are errors", "help": "Any warning fails the build (--deny-warnings).", "type": "bool", "default": false },
                    { "key": "allow_open_mesh", "label": "Allow open meshes", "help": "Exports meshes that are not closed: fine for viewing, not for slicing (--allow-open-mesh).", "type": "bool", "default": false }
                ]
            },
            {
                "title": "Limits",
                "fields": [
                    { "key": "max_triangles", "label": "Max triangles", "help": "0 keeps the value from sloth.toml.", "type": "number", "default": 0, "min": 0, "max": 1e10 },
                    { "key": "max_cells", "label": "Max field cells", "help": "0 keeps the value from sloth.toml.", "type": "number", "default": 0, "min": 0, "max": 1e10 }
                ]
            }
        ]
    })
}

/// Deriva tutti i metadati del linguaggio direttamente dai crate del motore.
pub fn language_metadata() -> LanguageMetadata {
    let keywords = KEYWORDS.iter().map(|(s, _)| (*s).to_string()).collect();
    let reserved = RESERVED.iter().map(|s| (*s).to_string()).collect();
    let builtins = REGISTRY.iter().map(builtin_meta).collect();
    let units = UNITS
        .iter()
        .map(|u| UnitMeta {
            name: u.name.to_string(),
            dim: u.dim.to_string(),
            factor: u.factor,
        })
        .collect();

    LanguageMetadata {
        keywords,
        reserved,
        builtins,
        units,
        option_schema: option_schema_json(),
    }
}

fn builtin_meta(sig: &Sig) -> BuiltinMeta {
    let params = sig
        .params
        .unwrap_or(&[])
        .iter()
        .map(|p| BuiltinParamMeta {
            name: p.name.to_string(),
            kind: format!("{:?}", p.kind),
            positional: p.pos,
            default: p.default.map(str::to_string),
        })
        .collect();
    BuiltinMeta {
        name: sig.name.to_string(),
        module: sig.module.to_string(),
        ret: format!("{:?}", sig.ret),
        params,
        signature: signature(sig),
    }
}

/// Converte un [`BuildOptionsDto`] in [`BuildOptions`] di `sloth-core`.
pub fn to_build_options(dto: &BuildOptionsDto) -> BuildOptions {
    let mut opts = BuildOptions {
        dry_run: dto.dry_run,
        deny_warnings: dto.deny_warnings,
        allow_open_mesh: dto.allow_open_mesh,
        jobs: dto.jobs.filter(|&j| j > 0),
        kernel: match dto.kernel.as_deref() {
            Some("manifold") => KernelChoice::Manifold,
            _ => KernelChoice::Auto,
        },
        ..Default::default()
    };
    for (k, v) in &dto.set {
        opts.set_overrides.insert(k.clone(), v.clone());
    }
    if let Some(only) = &dto.only
        && !only.is_empty()
    {
        opts.only = Some(only.iter().cloned().collect());
    }
    if let Some(mt) = dto.max_triangles
        && mt > 0
    {
        opts.limits.max_triangles = mt;
    }
    if let Some(mc) = dto.max_cells
        && mc > 0
    {
        opts.limits.max_cells = mc;
    }
    opts.dfam.set_lenient(dto.lenient);
    for (code, level) in &dto.dfam {
        let _ = opts.dfam.set(code, level);
    }
    for fmt in &dto.exports {
        match fmt.as_str() {
            "3mf" => opts.export_3mf = true,
            "obj" => opts.export_obj = true,
            "ply" => opts.export_ply = true,
            "glb" => opts.export_glb = true,
            "png" => opts.export_png = true,
            _ => {}
        }
    }
    opts
}

/// Localizza in-place `message` e `help` dei diagnostici per la lingua richiesta.
pub fn localize_diagnostics(diags: &mut [Diagnostic], lang: Option<&str>) {
    let lang = lang.and_then(Lang::parse).unwrap_or(Lang::En);
    if lang == Lang::En {
        return;
    }
    for d in diags {
        let (msg, help) = sloth_diag::i18n::localize(d, lang);
        d.message = msg;
        d.help = help;
    }
}

/// Formatta un sorgente Sloth.
pub fn format_checked(path: &str, source: &str) -> Result<(String, bool), Vec<Diagnostic>> {
    let norm = normalize_source(source);
    let formatted = format_source(path, source).map_err(|r| r.diagnostics)?;
    let changed = formatted != norm;
    Ok((formatted, changed))
}

/// Migra un sorgente Sloth 1.x verso `sloth 2.0;`.
pub fn migrate_checked(path: &str, source: &str) -> Result<(String, bool), Vec<Diagnostic>> {
    let norm = normalize_source(source);
    let migrated = migrate_source(path, source).map_err(|r| r.diagnostics)?;
    let changed = migrated != norm;
    Ok((migrated, changed))
}

/// Conta i token lessicali di un sorgente (esclusi EOF).
pub fn count_tokens(path: &str, source: &str) -> usize {
    let norm = normalize_source(source);
    let sf = SourceFile::new(path, &norm);
    let lex_out = lex(&sf);
    lex_out
        .tokens
        .iter()
        .filter(|t| !matches!(t.kind, TokenKind::Eof))
        .count()
}

/// Genera il file `.sloth` di calibrazione per la stampante indicata.
pub fn calibrate_source(printer: &str) -> String {
    format!(
        r#"sloth 1.2;

process {{
    printer: "{printer}",
    material: "pla",
    nozzle: 0.4mm,
    layer: 0.2mm,
    quality: "standard",
}};

// Calibration plate: holes (2..6mm), pegs, bridge, overhang ramp.
part CalibrationPlate() {{
    let base = box(size: [80mm, 30mm, 4mm]);
    let h1 = move(cylinder(d: 2mm, h: 6mm), by: [-28mm, 0mm, -1mm]);
    let h2 = move(cylinder(d: 4mm, h: 6mm), by: [-16mm, 0mm, -1mm]);
    let h3 = move(cylinder(d: 6mm, h: 6mm), by: [-2mm, 0mm, -1mm]);
    let p1 = move(cylinder(d: 2mm, h: 8mm), by: [14mm, 0mm, 4mm]);
    let p2 = move(cylinder(d: 4mm, h: 8mm), by: [26mm, 0mm, 4mm]);
    (base - h1 - h2 - h3) + p1 + p2
}}
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_matches_engine_registries() {
        let meta = language_metadata();
        assert_eq!(meta.keywords.len(), KEYWORDS.len());
        assert!(meta.keywords.contains(&"param".to_string()));
        assert_eq!(meta.builtins.len(), REGISTRY.len());
        assert_eq!(meta.units.len(), UNITS.len());
        assert_eq!(meta.option_schema["groups"].as_array().unwrap().len(), 3);
    }

    #[test]
    fn calibration_source_checks_clean() {
        let src = calibrate_source("bambu-a1");
        let out = sloth_core::check_source("calibrate.sloth", &src, false, false);
        assert_eq!(
            out.report.summary.errors, 0,
            "calibration errors: {:?}",
            out.report.diagnostics
        );
    }
}
