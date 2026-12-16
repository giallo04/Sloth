// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! The build options shown in the web UI, mapped to the flags documented in
//! `docs/cli.md`.
//!
//! This table is the only place that links a UI option to a `sloth` flag, and
//! the browser can only choose values from it: unknown keys, wrong types and
//! out-of-range numbers are rejected, so no arbitrary argument ever reaches
//! the subprocess.

use serde_json::{Map, Value, json};
use std::time::Duration;

pub enum Kind {
    Bool(bool),
    Enum {
        default: &'static str,
        values: &'static [&'static str],
    },
    Num {
        default: f64,
        min: f64,
        max: f64,
        unit: &'static str,
        int: bool,
    },
}

pub struct Opt {
    pub key: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: Kind,
    /// CLI flag passed when the value differs from the default.
    /// `None` for options handled by the server itself.
    pub flag: Option<&'static str>,
    /// Text put before the value, for `--limit max_cells=N` style flags.
    pub prefix: &'static str,
    /// Passed to `sloth check` as well as to `sloth build`.
    pub common: bool,
}

const TIMEOUT_KEY: &str = "timeout_s";

pub const OPTS: &[Opt] = &[
    Opt {
        key: "jobs",
        group: "Build",
        label: "Parallel jobs",
        help: "0 uses the compiler default.",
        kind: Kind::Num {
            default: 0.0,
            min: 0.0,
            max: 256.0,
            unit: "",
            int: true,
        },
        flag: Some("--jobs"),
        prefix: "",
        common: false,
    },
    Opt {
        key: "kernel",
        group: "Build",
        label: "Geometry kernel",
        help: "`auto` is Manifold.",
        kind: Kind::Enum {
            default: "auto",
            values: &["auto", "manifold"],
        },
        flag: Some("--kernel"),
        prefix: "",
        common: false,
    },
    Opt {
        key: "lang",
        group: "Build",
        label: "Message language",
        help: "`auto` follows SLOTH_LANG.",
        kind: Kind::Enum {
            default: "auto",
            values: &["auto", "en", "it"],
        },
        flag: Some("--lang"),
        prefix: "",
        common: true,
    },
    Opt {
        key: TIMEOUT_KEY,
        group: "Build",
        label: "Time limit",
        help: "The studio stops a build that runs longer.",
        kind: Kind::Num {
            default: 120.0,
            min: 5.0,
            max: 900.0,
            unit: "s",
            int: true,
        },
        flag: None,
        prefix: "",
        common: false,
    },
    Opt {
        key: "lenient",
        group: "Printability",
        label: "Lenient export",
        help: "Permissive export (--lenient).",
        kind: Kind::Bool(false),
        flag: Some("--lenient"),
        prefix: "",
        common: false,
    },
    Opt {
        key: "deny_warnings",
        group: "Printability",
        label: "Warnings are errors",
        help: "Any warning fails the build (--deny-warnings).",
        kind: Kind::Bool(false),
        flag: Some("--deny-warnings"),
        prefix: "",
        common: true,
    },
    Opt {
        key: "allow_open_mesh",
        group: "Printability",
        label: "Allow open meshes",
        help: "Exports meshes that are not closed: fine for viewing, not for slicing (--allow-open-mesh).",
        kind: Kind::Bool(false),
        flag: Some("--allow-open-mesh"),
        prefix: "",
        common: false,
    },
    Opt {
        key: "max_triangles",
        group: "Limits",
        label: "Max triangles",
        help: "0 keeps the value from sloth.toml.",
        kind: Kind::Num {
            default: 0.0,
            min: 0.0,
            max: 1e10,
            unit: "",
            int: true,
        },
        flag: Some("--limit"),
        prefix: "max_triangles=",
        common: false,
    },
    Opt {
        key: "max_cells",
        group: "Limits",
        label: "Max field cells",
        help: "0 keeps the value from sloth.toml.",
        kind: Kind::Num {
            default: 0.0,
            min: 0.0,
            max: 1e10,
            unit: "",
            int: true,
        },
        flag: Some("--limit"),
        prefix: "max_cells=",
        common: false,
    },
];

/// Schema in the shape the frontend expects.
pub fn schema_json() -> Value {
    let mut groups: Vec<(&str, Vec<Value>)> = Vec::new();
    for o in OPTS {
        let mut f = json!({ "key": o.key, "label": o.label, "help": o.help });
        match &o.kind {
            Kind::Bool(d) => {
                f["type"] = "bool".into();
                f["default"] = (*d).into();
            }
            Kind::Enum { default, values } => {
                f["type"] = "enum".into();
                f["default"] = (*default).into();
                f["values"] = json!(values);
            }
            Kind::Num {
                default,
                min,
                max,
                unit,
                ..
            } => {
                f["type"] = "number".into();
                f["default"] = (*default).into();
                f["min"] = (*min).into();
                f["max"] = (*max).into();
                if !unit.is_empty() {
                    f["unit"] = (*unit).into();
                }
            }
        }
        match groups.iter_mut().find(|(g, _)| *g == o.group) {
            Some((_, v)) => v.push(f),
            None => groups.push((o.group, vec![f])),
        }
    }
    json!({ "groups": groups.into_iter().map(|(t, f)| json!({ "title": t, "fields": f })).collect::<Vec<_>>() })
}

pub struct Resolved {
    /// Flags for both `sloth check` and `sloth build`.
    pub common: Vec<String>,
    /// Flags for `sloth build` only.
    pub args: Vec<String>,
    pub timeout: Duration,
}

fn emit(o: &Opt, value: Option<String>, common: &mut Vec<String>, args: &mut Vec<String>) {
    let Some(flag) = o.flag else { return };
    let target = if o.common { common } else { args };
    target.push(flag.to_string());
    if let Some(v) = value {
        target.push(format!("{}{}", o.prefix, v));
    }
}

/// Validates the values sent by the browser and turns them into CLI arguments.
pub fn resolve(input: &Map<String, Value>) -> Result<Resolved, String> {
    if let Some(k) = input
        .keys()
        .find(|k| !OPTS.iter().any(|o| o.key == k.as_str()))
    {
        return Err(format!("unknown option `{k}`"));
    }
    let (mut common, mut args) = (Vec::new(), Vec::new());
    let mut timeout = Duration::from_secs(120);
    for o in OPTS {
        let Some(v) = input.get(o.key) else { continue };
        match &o.kind {
            Kind::Bool(d) => {
                let b = v
                    .as_bool()
                    .ok_or_else(|| format!("`{}` must be true or false", o.label))?;
                if b != *d {
                    emit(o, None, &mut common, &mut args);
                }
            }
            Kind::Enum { default, values } => {
                let s = v
                    .as_str()
                    .ok_or_else(|| format!("`{}` must be text", o.label))?;
                if !values.contains(&s) {
                    return Err(format!("`{}` has no value `{s}`", o.label));
                }
                if s != *default {
                    emit(o, Some(s.to_string()), &mut common, &mut args);
                }
            }
            Kind::Num {
                default,
                min,
                max,
                int,
                ..
            } => {
                let n = v
                    .as_f64()
                    .ok_or_else(|| format!("`{}` must be a number", o.label))?;
                if n < *min || n > *max || (*int && n.fract() != 0.0) {
                    return Err(format!("`{}` is out of range ({min} to {max})", o.label));
                }
                if o.key == TIMEOUT_KEY {
                    timeout = Duration::from_secs(n as u64);
                } else if n != *default {
                    let text = if *int {
                        (n as i64).to_string()
                    } else {
                        n.to_string()
                    };
                    emit(o, Some(text), &mut common, &mut args);
                }
            }
        }
    }
    Ok(Resolved {
        common,
        args,
        timeout,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn defaults_add_no_flags() {
        let r = resolve(&m(json!({"jobs":0,"kernel":"auto","lang":"auto","lenient":false,"max_cells":0,"timeout_s":120}))).unwrap();
        assert!(r.args.is_empty() && r.common.is_empty());
    }

    #[test]
    fn changed_values_become_flags() {
        let r = resolve(&m(json!({"jobs":4,"lenient":true,"lang":"it","deny_warnings":true,"max_triangles":500000,"timeout_s":30}))).unwrap();
        assert_eq!(
            r.args,
            [
                "--jobs",
                "4",
                "--lenient",
                "--limit",
                "max_triangles=500000"
            ]
        );
        assert_eq!(r.common, ["--lang", "it", "--deny-warnings"]);
        assert_eq!(r.timeout.as_secs(), 30);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(resolve(&m(json!({"evil":"--out /etc"}))).is_err());
        assert!(resolve(&m(json!({"kernel":"bsp"}))).is_err());
        assert!(resolve(&m(json!({"jobs":-1}))).is_err());
        assert!(resolve(&m(json!({"jobs":1.5}))).is_err());
        assert!(resolve(&m(json!({"lenient":"yes"}))).is_err());
        assert!(resolve(&m(json!({"jobs":null}))).is_err());
    }

    #[test]
    fn schema_has_groups() {
        assert_eq!(schema_json()["groups"].as_array().unwrap().len(), 3);
    }
}
