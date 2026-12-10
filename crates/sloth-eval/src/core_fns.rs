// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! std::core (§9.1): funzioni numeriche, di lista e vettoriali (M-25, gruppo A).
//! Solo valutatore: nessuna geometria, quindi niente `EvalContext`.

use crate::stdlib::{EvalArg, get_arg};
use crate::value::Value;
use sloth_units::Dim;

#[cfg(test)]
pub(crate) const NAMES: &[&str] = &[
    "sign",
    "round_to",
    "lerp",
    "range",
    "linspace",
    "sum",
    "reverse",
    "slice",
    "rand",
    "dot",
    "cross",
    "norm",
    "normalize",
    "distance",
    "angle_between",
    "concat",
    "flatten",
    "zip",
    "enumerate",
    "sort",
    "polar",
    "cylindrical",
];

/// Limite provvisorio sulla lunghezza di una lista (da allineare a §5.5).
const MAX_LIST_LEN: f64 = 1_000_000.0;

fn coded(code: &str, msg: impl AsRef<str>) -> String {
    format!("{code}: {}", msg.as_ref())
}

pub(crate) fn call_core(name: &str, args: &[EvalArg]) -> Option<Result<Value, String>> {
    let r = match name {
        "sign" => sign(args),
        "round_to" => round_to(args),
        "lerp" => lerp(args),
        "range" => range(args),
        "linspace" => linspace(args),
        "sum" => sum(args),
        "reverse" => reverse(args),
        "concat" => concat(args),
        "flatten" => flatten(args),
        "zip" => zip(args),
        "enumerate" => enumerate(args),
        "sort" => sort(args),
        "polar" => polar(args),
        "cylindrical" => cylindrical(args),
        "slice" => slice(args),
        "rand" => rand(args),
        "dot" => dot(args),
        "cross" => cross(args),
        "norm" => norm(args),
        "normalize" => normalize(args),
        "distance" => distance(args),
        "angle_between" => angle_between(args),
        _ => return None,
    };
    Some(r)
}

// ---------- helper ----------

fn num(args: &[EvalArg], pos: usize, name: &str) -> Result<(f64, Dim), String> {
    let v = get_arg(args, pos, name).ok_or_else(|| format!("missing argument `{name}`"))?;
    match (v.as_f64(), v.as_dim()) {
        (Some(x), Some(d)) => Ok((x, d)),
        _ => Err(format!("argument `{name}` must be numeric")),
    }
}

fn same_dim(a: Dim, b: Dim, what: &str) -> Result<(), String> {
    if a == b {
        Ok(())
    } else {
        Err(coded("E4001", format!("dimension mismatch in `{what}`")))
    }
}

fn is_int(args: &[EvalArg], pos: usize, name: &str) -> bool {
    matches!(get_arg(args, pos, name), Some(Value::Int(_)))
}

fn int_arg(args: &[EvalArg], pos: usize, name: &str) -> Result<i64, String> {
    get_arg(args, pos, name)
        .and_then(Value::as_i64)
        .ok_or_else(|| format!("argument `{name}` must be an Int"))
}

fn vec_arg(args: &[EvalArg], pos: usize, name: &str) -> Result<Vec<f64>, String> {
    let v = get_arg(args, pos, name).ok_or_else(|| format!("missing argument `{name}`"))?;
    v.as_vec2()
        .map(|a| a.to_vec())
        .or_else(|| v.as_vec3().map(|a| a.to_vec()))
        .ok_or_else(|| format!("argument `{name}` must be a Vec2 or Vec3"))
}

fn vec_pair(args: &[EvalArg]) -> Result<(Vec<f64>, Vec<f64>), String> {
    let a = vec_arg(args, 0, "a")?;
    let b = vec_arg(args, 1, "b")?;
    if a.len() != b.len() {
        return Err(coded("E4001", "vector size mismatch"));
    }
    Ok((a, b))
}

fn dot_raw(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn norm_raw(a: &[f64]) -> f64 {
    dot_raw(a, a).sqrt()
}

// ---------- numeriche ----------

fn sign(args: &[EvalArg]) -> Result<Value, String> {
    let (x, _) = num(args, 0, "x")?;
    Ok(Value::Int(if x > 0.0 {
        1
    } else if x < 0.0 {
        -1
    } else {
        0
    }))
}

fn round_to(args: &[EvalArg]) -> Result<Value, String> {
    let (x, d) = num(args, 0, "x")?;
    let (s, sd) = num(args, 1, "step")?;
    same_dim(d, sd, "round_to")?;
    if s == 0.0 {
        return Err(coded("E5102", "`round_to` step must not be zero"));
    }
    // f64::round: metà lontano da zero.
    Ok(Value::from_dim((x / s).round() * s, d))
}

/// Dimensione comune di due valori (`min`/`max`/`clamp`): lo zero senza unita' vale per ogni dimensione.
pub(crate) fn common_dim(a: &Value, b: &Value, fname: &str) -> Result<Dim, String> {
    let da = a.as_dim().unwrap_or(Dim::NUM);
    let db = b.as_dim().unwrap_or(Dim::NUM);
    if da == db {
        return Ok(da);
    }
    if da.is_num() && a.as_f64() == Some(0.0) {
        return Ok(db);
    }
    if db.is_num() && b.as_f64() == Some(0.0) {
        return Ok(da);
    }
    Err(coded(
        "E4001",
        format!("`{fname}` needs arguments with the same dimension ({da} vs {db})"),
    ))
}

fn lerp(args: &[EvalArg]) -> Result<Value, String> {
    let (a, da) = num(args, 0, "a")?;
    let (b, db) = num(args, 1, "b")?;
    let (t, dt) = num(args, 2, "t")?;
    same_dim(da, db, "lerp")?;
    if !dt.is_num() {
        return Err(coded("E4001", "`lerp` parameter `t` must be dimensionless"));
    }
    Ok(Value::from_dim(a + (b - a) * t, da))
}

// ---------- liste ----------

fn range(args: &[EvalArg]) -> Result<Value, String> {
    // `range(stop)` e `range(start, stop)`: start = 0 e step = 1 solo senza unita'.
    let (first, da) = num(args, 0, "start")?;
    let stop_given = get_arg(args, 1, "stop").is_some();
    let step_given = get_arg(args, 2, "step").is_some();
    let (a, b) = if stop_given {
        let (b, db) = num(args, 1, "stop")?;
        same_dim(da, db, "range")?;
        (first, b)
    } else {
        (0.0, first)
    };
    let s = if step_given {
        let (s, ds) = num(args, 2, "step")?;
        same_dim(da, ds, "range")?;
        s
    } else if da.is_num() {
        1.0
    } else {
        return Err(coded(
            "E5120",
            "`range` needs an explicit `step` for values with a unit",
        ));
    };
    if s == 0.0 {
        return Err(coded("E5120", "`range` step must not be zero"));
    }
    let span = b - a;
    if span == 0.0 {
        return Ok(Value::List(Vec::new()));
    }
    if span.signum() != s.signum() {
        return Err(coded("E5120", "`range` step has the wrong sign"));
    }
    let n_f = (span / s - 1e-9).ceil();
    if !n_f.is_finite() || n_f > MAX_LIST_LEN {
        return Err(coded("E5120", "`range` produces too many elements"));
    }
    let n = n_f as usize; // n_f <= 0 satura a 0
    let all_int = is_int(args, 0, "start")
        && (!stop_given || is_int(args, 1, "stop"))
        && (!step_given || is_int(args, 2, "step"));
    let items = (0..n)
        .map(|i| {
            let v = a + i as f64 * s;
            if all_int {
                Value::Int(v as i64)
            } else {
                Value::from_dim(v, da)
            }
        })
        .collect();
    Ok(Value::List(items))
}

fn linspace(args: &[EvalArg]) -> Result<Value, String> {
    let (a, da) = num(args, 0, "start")?;
    let (b, db) = num(args, 1, "stop")?;
    same_dim(da, db, "linspace")?;
    let n = int_arg(args, 2, "count")?;
    if n < 2 {
        return Err(coded("E5103", "`linspace` requires `count >= 2`"));
    }
    if n as f64 > MAX_LIST_LEN {
        return Err(coded("E5120", "`linspace` produces too many elements"));
    }
    let last = (n - 1) as f64;
    let items = (0..n)
        .map(|i| {
            let v = if i == n - 1 {
                b
            } else {
                a + (b - a) * (i as f64) / last
            };
            Value::from_dim(v, da)
        })
        .collect();
    Ok(Value::List(items))
}

fn list_arg<'a>(args: &'a [EvalArg], name: &str) -> Result<&'a Vec<Value>, String> {
    match get_arg(args, 0, name) {
        Some(Value::List(items)) => Ok(items),
        _ => Err(format!("argument `{name}` must be a List")),
    }
}

fn sum(args: &[EvalArg]) -> Result<Value, String> {
    let items = list_arg(args, "l")?;
    if items.is_empty() {
        // Proposta: la spec non definisce la somma di una lista vuota.
        return Err(coded("E5111", "`sum` of an empty list"));
    }
    let d0 = items[0]
        .as_dim()
        .ok_or("list elements must be numeric".to_string())?;
    let mut acc = 0.0;
    let mut all_int = true;
    for it in items {
        let (Some(v), Some(d)) = (it.as_f64(), it.as_dim()) else {
            return Err("list elements must be numeric".to_string());
        };
        same_dim(d0, d, "sum")?;
        acc += v;
        all_int &= matches!(it, Value::Int(_));
    }
    Ok(if all_int {
        Value::Int(acc as i64)
    } else {
        Value::from_dim(acc, d0)
    })
}

/// Sequenza di valori: una `List`, oppure un `Vec2`/`Vec3` letto come lista di numeri
/// (i letterali `[1, 2]` e `[3mm, 1mm, 2mm]` sono vettori).
fn list_arg_at(args: &[EvalArg], pos: usize, name: &str) -> Result<Vec<Value>, String> {
    match get_arg(args, pos, name) {
        Some(Value::List(l)) => Ok(l.clone()),
        Some(Value::Vec2(c, d)) => Ok(c.iter().map(|x| Value::from_dim(*x, *d)).collect()),
        Some(Value::Vec3(c, d)) => Ok(c.iter().map(|x| Value::from_dim(*x, *d)).collect()),
        Some(_) => Err(format!("argument `{name}` must be a List")),
        None => Err(format!("missing argument `{name}`")),
    }
}

/// M-61a: concatena due liste.
fn concat(args: &[EvalArg]) -> Result<Value, String> {
    let mut out = list_arg_at(args, 0, "a")?.clone();
    out.extend(list_arg_at(args, 1, "b")?.iter().cloned());
    Ok(Value::List(out))
}

/// M-61a: appiattisce di un livello; gli elementi non-lista restano invariati.
fn flatten(args: &[EvalArg]) -> Result<Value, String> {
    let mut out = Vec::new();
    for it in &list_arg_at(args, 0, "l")? {
        match it {
            Value::List(inner) => out.extend(inner.iter().cloned()),
            Value::Vec2(c, d) => out.extend(c.iter().map(|x| Value::from_dim(*x, *d))),
            Value::Vec3(c, d) => out.extend(c.iter().map(|x| Value::from_dim(*x, *d))),
            other => out.push(other.clone()),
        }
    }
    Ok(Value::List(out))
}

/// M-61a: coppie `[a_i, b_i]`, troncate alla lista piu' corta.
fn zip(args: &[EvalArg]) -> Result<Value, String> {
    let a = list_arg_at(args, 0, "a")?;
    let b = list_arg_at(args, 1, "b")?;
    Ok(Value::List(
        a.iter()
            .zip(b.iter())
            .map(|(x, y)| Value::List(vec![x.clone(), y.clone()]))
            .collect(),
    ))
}

/// M-61a: coppie `[indice, elemento]` con indice Int da 0.
fn enumerate(args: &[EvalArg]) -> Result<Value, String> {
    Ok(Value::List(
        list_arg_at(args, 0, "l")?
            .iter()
            .enumerate()
            .map(|(i, x)| Value::List(vec![Value::Int(i as i64), x.clone()]))
            .collect(),
    ))
}

/// M-61a: ordina numeri della stessa dimensione (crescente, `desc: true` decrescente).
fn sort(args: &[EvalArg]) -> Result<Value, String> {
    let items = list_arg_at(args, 0, "l")?;
    let items = &items;
    let desc = matches!(get_arg(args, usize::MAX, "desc"), Some(Value::Bool(true)));
    let mut keyed: Vec<(f64, &Value)> = Vec::with_capacity(items.len());
    let mut d0: Option<Dim> = None;
    for it in items {
        let (Some(v), Some(d)) = (it.as_f64(), it.as_dim()) else {
            return Err("list elements must be numeric".to_string());
        };
        match d0 {
            None => d0 = Some(d),
            Some(p) => same_dim(p, d, "sort")?,
        }
        keyed.push((v, it));
    }
    keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
    if desc {
        keyed.reverse();
    }
    Ok(Value::List(
        keyed.into_iter().map(|(_, v)| v.clone()).collect(),
    ))
}

/// M-61a: `min(list)` / `max(list)`; conserva l'unita' dell'elemento scelto.
pub(crate) fn list_extreme(args: &[EvalArg], is_min: bool) -> Result<Value, String> {
    let name = if is_min { "min" } else { "max" };
    let items = list_arg_at(args, 0, "a")?;
    let items = &items;
    if items.is_empty() {
        return Err(coded("E5111", format!("`{name}` of an empty list")));
    }
    let mut best: Option<(f64, Dim, &Value)> = None;
    for it in items {
        let (Some(v), Some(d)) = (it.as_f64(), it.as_dim()) else {
            return Err("list elements must be numeric".to_string());
        };
        best = match best {
            None => Some((v, d, it)),
            Some((bv, bd, bi)) => {
                same_dim(bd, d, name)?;
                if (is_min && v < bv) || (!is_min && v > bv) {
                    Some((v, d, it))
                } else {
                    Some((bv, bd, bi))
                }
            }
        };
    }
    best.map(|b| b.2.clone())
        .ok_or_else(|| coded("E5111", format!("`{name}` of an empty list")))
}

/// M-61a: `polar(r, angle)` -> `Vec2` con la dimensione di `r`.
fn polar(args: &[EvalArg]) -> Result<Value, String> {
    let (r, d) = num(args, 0, "r")?;
    let (a, da) = num(args, 1, "angle")?;
    if da != Dim::ANGLE {
        return Err(coded("E4001", "`polar` expects an Angle as `angle`"));
    }
    Ok(Value::Vec2([r * a.cos(), r * a.sin()], d))
}

/// M-61a: `cylindrical(r, angle, z)` -> `Vec3`; `r` e `z` stessa dimensione.
fn cylindrical(args: &[EvalArg]) -> Result<Value, String> {
    let (r, d) = num(args, 0, "r")?;
    let (a, da) = num(args, 1, "angle")?;
    let (z, dz) = num(args, 2, "z")?;
    if da != Dim::ANGLE {
        return Err(coded("E4001", "`cylindrical` expects an Angle as `angle`"));
    }
    same_dim(d, dz, "cylindrical")?;
    Ok(Value::Vec3([r * a.cos(), r * a.sin(), z], d))
}

fn reverse(args: &[EvalArg]) -> Result<Value, String> {
    let mut items = list_arg(args, "l")?.clone();
    items.reverse();
    Ok(Value::List(items))
}

fn slice(args: &[EvalArg]) -> Result<Value, String> {
    let first = get_arg(args, 0, "l").or_else(|| get_arg(args, 0, "s"));
    match first {
        Some(Value::List(items)) => {
            let from = int_arg(args, 1, "from")?;
            let to = int_arg(args, 2, "to")?;
            let len = items.len() as i64;
            // Semantica assunta: intervallo semi-aperto [from, to), base 0.
            if from < 0 || to < from || to > len {
                return Err(coded(
                    "E5110",
                    format!("slice {from}..{to} out of bounds for list of length {len}"),
                ));
            }
            Ok(Value::List(items[from as usize..to as usize].to_vec()))
        }
        _ => Err("`slice` expects a `List` or a `Solid`".to_string()),
    }
}

// ---------- rand ----------

fn splitmix32(state: &mut u32) -> u32 {
    *state = state.wrapping_add(0x9E37_79B9);
    let mut t = *state ^ (*state >> 16);
    t = t.wrapping_mul(0x21F0_AAAD);
    t ^= t >> 15;
    t = t.wrapping_mul(0x735A_2D97);
    t ^ (t >> 15)
}

fn xoshiro128ss(s: &mut [u32; 4]) -> u32 {
    let result = s[1].wrapping_mul(5).rotate_left(7).wrapping_mul(9);
    let t = s[1] << 9;
    s[2] ^= s[0];
    s[3] ^= s[1];
    s[1] ^= s[2];
    s[0] ^= s[3];
    s[2] ^= t;
    s[3] = s[3].rotate_left(11);
    result
}

pub(crate) fn rand_value(seed: i64, index: i64) -> f64 {
    let mut st = (seed as u32) ^ (index as u32).wrapping_mul(0x9E37_79B9);
    let mut s = [0u32; 4];
    for w in &mut s {
        *w = splitmix32(&mut st);
    }
    let a = xoshiro128ss(&mut s);
    let b = xoshiro128ss(&mut s);
    (f64::from(a >> 5) * 67_108_864.0 + f64::from(b >> 6)) / 9_007_199_254_740_992.0
}

fn rand(args: &[EvalArg]) -> Result<Value, String> {
    let seed = int_arg(args, 0, "seed")?;
    let index = int_arg(args, 1, "index")?;
    Ok(Value::Num(rand_value(seed, index)))
}

// ---------- vettori ----------
// Value::Vec2/Vec3 portano la dimensione: dot = prodotto delle dimensioni,\n// norm/distance = dimensione del vettore, normalize = adimensionale.

/// Dimensione di un argomento vettoriale (`NUM` se non è un vettore).
fn arg_vec_dim(args: &[EvalArg], pos: usize, name: &str) -> Dim {
    get_arg(args, pos, name)
        .and_then(Value::vec_dim)
        .unwrap_or(Dim::NUM)
}

/// Dimensione comune di due vettori: un operando adimensionale (p.es. `[0, 0]`) cede
/// all'altro; due dimensioni diverse e non nulle sono un errore `E4001`.
fn common_vec_dim(a: Dim, b: Dim, what: &str) -> Result<Dim, String> {
    if a == Dim::NUM {
        Ok(b)
    } else if b == Dim::NUM || a == b {
        Ok(a)
    } else {
        Err(coded("E4001", format!("dimension mismatch in `{what}`")))
    }
}

fn dot(args: &[EvalArg]) -> Result<Value, String> {
    let (a, b) = vec_pair(args)?;
    let dim = arg_vec_dim(args, 0, "a")
        .checked_mul(arg_vec_dim(args, 1, "b"))
        .map_err(|_| coded("E4003", "dimension exponent out of range"))?;
    Ok(Value::from_dim(dot_raw(&a, &b), dim))
}
fn cross(args: &[EvalArg]) -> Result<Value, String> {
    let (Some(a), Some(b)) = (
        get_arg(args, 0, "a").and_then(Value::as_vec3),
        get_arg(args, 1, "b").and_then(Value::as_vec3),
    ) else {
        return Err("`cross` expects two `Vec3` arguments".to_string());
    };
    Ok(Value::Vec3(
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ],
        sloth_units::Dim::LENGTH,
    ))
}

fn norm(args: &[EvalArg]) -> Result<Value, String> {
    let v = vec_arg(args, 0, "v")?;
    Ok(Value::from_dim(norm_raw(&v), arg_vec_dim(args, 0, "v")))
}
fn normalize(args: &[EvalArg]) -> Result<Value, String> {
    let v = vec_arg(args, 0, "v")?;
    let n = norm_raw(&v);
    if n == 0.0 {
        return Err(coded("E5103", "`normalize` of a zero vector"));
    }
    let u: Vec<f64> = v.iter().map(|x| x / n).collect();
    // il versore e' adimensionale
    Ok(if u.len() == 2 {
        Value::Vec2([u[0], u[1]], Dim::NUM)
    } else {
        Value::Vec3([u[0], u[1], u[2]], Dim::NUM)
    })
}
fn distance(args: &[EvalArg]) -> Result<Value, String> {
    let (a, b) = vec_pair(args)?;
    let dim = common_vec_dim(
        arg_vec_dim(args, 0, "a"),
        arg_vec_dim(args, 1, "b"),
        "distance",
    )?;
    let d: Vec<f64> = a.iter().zip(&b).map(|(x, y)| x - y).collect();
    Ok(Value::from_dim(norm_raw(&d), dim))
}
fn angle_between(args: &[EvalArg]) -> Result<Value, String> {
    let (a, b) = vec_pair(args)?;
    let (na, nb) = (norm_raw(&a), norm_raw(&b));
    if na == 0.0 || nb == 0.0 {
        return Err(coded("E5103", "`angle_between` of a zero vector"));
    }
    let c = (dot_raw(&a, &b) / (na * nb)).clamp(-1.0, 1.0);
    Ok(Value::Qty {
        value: c.acos(),
        dim: Dim::ANGLE,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(v: Value) -> EvalArg {
        EvalArg {
            name: None,
            value: v,
        }
    }
    fn len(x: f64) -> Value {
        Value::Qty {
            value: x,
            dim: Dim::LENGTH,
        }
    }
    fn call(name: &str, args: Vec<Value>) -> Result<Value, String> {
        let args: Vec<EvalArg> = args.into_iter().map(a).collect();
        call_core(name, &args).expect("builtin handled")
    }
    fn f(v: Result<Value, String>) -> f64 {
        v.unwrap().as_f64().unwrap()
    }
    fn items(v: Result<Value, String>) -> Vec<f64> {
        match v.unwrap() {
            Value::List(l) => l.iter().map(|x| x.as_f64().unwrap()).collect(),
            other => panic!("not a list: {other:?}"),
        }
    }

    #[test]
    fn every_name_is_handled() {
        for n in NAMES {
            assert!(call_core(n, &[]).is_some(), "{n}");
        }
    }

    #[test]
    fn sign_and_round_to() {
        assert!(matches!(call("sign", vec![len(-3.0)]), Ok(Value::Int(-1))));
        assert!(matches!(
            call("sign", vec![Value::Int(0)]),
            Ok(Value::Int(0))
        ));
        assert!(matches!(
            call("sign", vec![Value::Num(2.5)]),
            Ok(Value::Int(1))
        ));
        assert_eq!(f(call("round_to", vec![len(2.5), len(1.0)])), 3.0);
        assert_eq!(f(call("round_to", vec![len(-2.5), len(1.0)])), -3.0);
        assert!((f(call("round_to", vec![len(1.23), len(0.5)])) - 1.0).abs() < 1e-12);
        let e = call("round_to", vec![len(1.0), len(0.0)]).unwrap_err();
        assert!(e.starts_with("E5102"), "{e}");
        // la dimensione si conserva
        let v = call("round_to", vec![len(1.3), len(0.5)]).unwrap();
        assert_eq!(v.as_dim(), Some(Dim::LENGTH));
    }

    #[test]
    fn lerp_keeps_dimension() {
        let v = call("lerp", vec![len(10.0), len(20.0), Value::Num(0.25)]).unwrap();
        assert_eq!(v.as_f64(), Some(12.5));
        assert_eq!(v.as_dim(), Some(Dim::LENGTH));
    }

    #[test]
    fn range_is_half_open() {
        assert_eq!(
            items(call(
                "range",
                vec![Value::Int(0), Value::Int(10), Value::Int(5)]
            )),
            [0.0, 5.0]
        );
        assert_eq!(
            items(call(
                "range",
                vec![Value::Int(0), Value::Int(10), Value::Int(3)]
            )),
            [0.0, 3.0, 6.0, 9.0]
        );
        assert_eq!(
            items(call(
                "range",
                vec![Value::Int(5), Value::Int(0), Value::Int(-2)]
            )),
            [5.0, 3.0, 1.0]
        );
        assert!(
            items(call(
                "range",
                vec![Value::Int(3), Value::Int(3), Value::Int(1)]
            ))
            .is_empty()
        );
        for bad in [
            call("range", vec![Value::Int(0), Value::Int(5), Value::Int(0)]),
            call("range", vec![Value::Int(0), Value::Int(5), Value::Int(-1)]),
        ] {
            assert!(bad.unwrap_err().starts_with("E5120"));
        }
        let l = call("range", vec![len(0.0), len(1.0), len(0.5)]).unwrap();
        match l {
            Value::List(v) => assert_eq!(v[1].as_dim(), Some(Dim::LENGTH)),
            _ => panic!(),
        }
    }

    #[test]
    fn linspace_includes_endpoints() {
        let l = items(call("linspace", vec![len(0.0), len(10.0), Value::Int(5)]));
        assert_eq!(l, [0.0, 2.5, 5.0, 7.5, 10.0]);
        let e = call("linspace", vec![len(0.0), len(1.0), Value::Int(1)]).unwrap_err();
        assert!(e.starts_with("E5103"));
    }

    #[test]
    fn sum_reverse_slice() {
        let l = Value::List(vec![len(1.0), len(2.0), len(3.0)]);
        let s = call("sum", vec![l.clone()]).unwrap();
        assert_eq!(s.as_f64(), Some(6.0));
        assert_eq!(s.as_dim(), Some(Dim::LENGTH));
        assert!(
            call("sum", vec![Value::List(vec![])])
                .unwrap_err()
                .starts_with("E5111")
        );
        let mixed = Value::List(vec![len(1.0), Value::Num(2.0)]);
        assert!(call("sum", vec![mixed]).unwrap_err().starts_with("E4001"));
        assert_eq!(items(call("reverse", vec![l.clone()])), [3.0, 2.0, 1.0]);
        assert_eq!(
            items(call("slice", vec![l.clone(), Value::Int(1), Value::Int(3)])),
            [2.0, 3.0]
        );
        assert!(items(call("slice", vec![l.clone(), Value::Int(2), Value::Int(2)])).is_empty());
        for (x, y) in [(-1, 2), (2, 1), (0, 4)] {
            let e = call("slice", vec![l.clone(), Value::Int(x), Value::Int(y)]).unwrap_err();
            assert!(e.starts_with("E5110"), "{x}..{y}: {e}");
        }
    }

    #[test]
    fn rand_is_deterministic_and_in_unit_interval() {
        for seed in [0, 1, 42, -7, 123_456_789] {
            for index in 0..50 {
                let v = rand_value(seed, index);
                assert!((0.0..1.0).contains(&v));
                assert_eq!(v, rand_value(seed, index));
            }
        }
        assert_ne!(rand_value(1, 0), rand_value(1, 1));
        assert_ne!(rand_value(1, 0), rand_value(2, 0));
        // Vettori generati da un'implementazione Python indipendente
        // (splitmix32 con costanti 0x9E3779B9/0x21F0AAAD/0x735A2D97 + xoshiro128**).
        let vectors: [(i64, i64, f64); 6] = [
            (0, 0, 0.41675133265905573),
            (1, 0, 0.09156953175513294),
            (1, 1, 0.7962358748952363),
            (42, 7, 0.0023389359887682204),
            (-7, 3, 0.425510669550894),
            (123_456_789, 99, 0.06317946232162497),
        ];
        for (seed, index, expected) in vectors {
            assert_eq!(
                rand_value(seed, index),
                expected,
                "seed={seed} index={index}"
            );
        }
    }

    #[test]
    fn vectors() {
        let x = Value::Vec3([1.0, 0.0, 0.0], sloth_units::Dim::LENGTH);
        let y = Value::Vec3([0.0, 1.0, 0.0], sloth_units::Dim::LENGTH);
        assert_eq!(f(call("dot", vec![x.clone(), y.clone()])), 0.0);
        assert_eq!(
            f(call(
                "dot",
                vec![
                    Value::Vec2([1.0, 2.0], sloth_units::Dim::LENGTH),
                    Value::Vec2([3.0, 4.0], sloth_units::Dim::LENGTH)
                ]
            )),
            11.0
        );
        match call("cross", vec![x.clone(), y.clone()]).unwrap() {
            Value::Vec3(v, _) => assert_eq!(v, [0.0, 0.0, 1.0]),
            other => panic!("{other:?}"),
        }
        assert_eq!(
            f(call(
                "norm",
                vec![Value::Vec2([3.0, 4.0], sloth_units::Dim::LENGTH)]
            )),
            5.0
        );
        match call(
            "normalize",
            vec![Value::Vec2([3.0, 4.0], sloth_units::Dim::LENGTH)],
        )
        .unwrap()
        {
            Value::Vec2(v, _) => assert!((v[0] - 0.6).abs() < 1e-12 && (v[1] - 0.8).abs() < 1e-12),
            other => panic!("{other:?}"),
        }
        let z = Value::Vec3([0.0; 3], sloth_units::Dim::LENGTH);
        assert!(
            call("normalize", vec![z.clone()])
                .unwrap_err()
                .starts_with("E5103")
        );
        assert!(
            call("angle_between", vec![z, x.clone()])
                .unwrap_err()
                .starts_with("E5103")
        );
        assert_eq!(
            f(call(
                "distance",
                vec![
                    Value::Vec3([1.0, 2.0, 3.0], sloth_units::Dim::LENGTH),
                    Value::Vec3([4.0, 6.0, 3.0], sloth_units::Dim::LENGTH)
                ]
            )),
            5.0
        );
        let ang = call("angle_between", vec![x, y]).unwrap();
        assert_eq!(ang.as_dim(), Some(Dim::ANGLE));
        assert!((ang.as_f64().unwrap() - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    }
}

#[cfg(test)]
mod vec_dim_fn_tests {
    use super::*;

    fn arg(v: Value) -> EvalArg {
        EvalArg {
            name: None,
            value: v,
        }
    }
    fn call(name: &str, vs: Vec<Value>) -> Result<Value, String> {
        let args: Vec<EvalArg> = vs.into_iter().map(arg).collect();
        call_core(name, &args).expect("builtin handled")
    }
    fn dim_of(v: Result<Value, String>) -> Dim {
        v.unwrap().as_dim().unwrap_or(Dim::NUM)
    }

    #[test]
    fn dot_multiplies_dimensions() {
        let a = Value::Vec3([1.0, 2.0, 3.0], Dim::LENGTH);
        let b = Value::Vec3([4.0, 5.0, 6.0], Dim::LENGTH);
        let r = call("dot", vec![a, b]).unwrap();
        assert_eq!(r.as_f64().unwrap(), 32.0);
        assert_eq!(r.as_dim(), Some(Dim::AREA));
        let n = call(
            "dot",
            vec![
                Value::Vec2([1.0, 2.0], Dim::NUM),
                Value::Vec2([3.0, 4.0], Dim::NUM),
            ],
        );
        assert_eq!(dim_of(n), Dim::NUM);
    }

    #[test]
    fn norm_and_distance_keep_dimension() {
        assert_eq!(
            dim_of(call("norm", vec![Value::Vec2([3.0, 4.0], Dim::LENGTH)])),
            Dim::LENGTH
        );
        assert_eq!(
            dim_of(call("norm", vec![Value::Vec2([3.0, 4.0], Dim::NUM)])),
            Dim::NUM
        );
        let d = call(
            "distance",
            vec![
                Value::Vec2([0.0, 0.0], Dim::LENGTH),
                Value::Vec2([3.0, 4.0], Dim::LENGTH),
            ],
        )
        .unwrap();
        assert_eq!(d.as_f64().unwrap(), 5.0);
        assert_eq!(d.as_dim(), Some(Dim::LENGTH));
    }

    #[test]
    fn distance_tolerates_dimensionless_operand_but_rejects_conflict() {
        let ok = call(
            "distance",
            vec![
                Value::Vec2([0.0, 0.0], Dim::NUM),
                Value::Vec2([3.0, 4.0], Dim::LENGTH),
            ],
        );
        assert_eq!(dim_of(ok), Dim::LENGTH);
        let err = call(
            "distance",
            vec![
                Value::Vec2([0.0, 0.0], Dim::AREA),
                Value::Vec2([3.0, 4.0], Dim::LENGTH),
            ],
        );
        assert!(err.unwrap_err().starts_with("E4001"));
    }

    #[test]
    fn normalize_is_dimensionless() {
        match call("normalize", vec![Value::Vec2([3.0, 4.0], Dim::LENGTH)]).unwrap() {
            Value::Vec2(v, d) => {
                assert_eq!(d, Dim::NUM);
                assert!((v[0] - 0.6).abs() < 1e-12 && (v[1] - 0.8).abs() < 1e-12);
            }
            other => panic!("atteso Vec2, ottenuto {other:?}"),
        }
    }
}
