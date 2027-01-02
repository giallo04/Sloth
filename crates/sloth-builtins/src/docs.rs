// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Documentation and examples for every builtin (M-36 phase 14, M-22).
//!
//! `DOCS` is the single source of the one-line description and of the minimal example of each
//! registered builtin. The reference (`sloth docs`) and the JSON dump (`sloth builtins --json`)
//! are generated from `REGISTRY` plus this table.

use crate::{ALT_SIGS, Kind, Param, REGISTRY, Sig, Visibility, visibility};
use std::fmt::Write as _;

/// Builtins whose example cannot be checked in isolation (they need external files).
pub const NO_CHECK: &[&str] = &["mesh"];

impl Kind {
    /// Name of the kind as written in the language.
    pub const fn name(self) -> &'static str {
        match self {
            Kind::BBox => "BBox",
            Kind::Volume => "Volume",
            Kind::Area => "Area",
            Kind::Mass => "Mass",
            Kind::Any => "Any",
            Kind::Bool => "Bool",
            Kind::Int => "Int",
            Kind::Num => "Num",
            Kind::Str => "Str",
            Kind::Length => "Length",
            Kind::Angle => "Angle",
            Kind::Vec2 => "Vec2",
            Kind::Vec3 => "Vec3",
            Kind::Shape2 => "Shape2",
            Kind::Solid => "Solid",
            Kind::Frame => "Frame",
            Kind::List => "List",
            Kind::LengthList => "LengthList",
            Kind::ShapeList => "ShapeList",
            Kind::Record => "Record",
            Kind::Field => "Field",
            Kind::Color => "Color",
        }
    }
}

fn entry(name: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    DOCS.iter().find(|e| e.0 == name)
}

impl Sig {
    /// One-line description (empty if the builtin is not documented).
    pub fn doc(&self) -> &'static str {
        entry(self.name).map_or("", |e| e.1)
    }

    /// Minimal example expression (empty if the builtin is not documented).
    pub fn example(&self) -> &'static str {
        entry(self.name).map_or("", |e| e.2)
    }
}

/// A complete source file that evaluates the example of `sig` (used by the example tests).
pub fn example_source(sig: &Sig) -> String {
    format!(
        "sloth 1.2;\nuse std::fasteners::*;\nuse std::enclosure::*;\n\npart Example {{\n    let value = {};\n    box(1mm)\n}}\n",
        sig.example()
    )
}

fn param_str(p: &Param) -> String {
    let q = if p.default.is_some() { "?" } else { "" };
    format!("{}{}: {}", p.name, q, p.kind.name())
}

/// Human-readable signature: positional parameters, then `;` and the named-only ones.
pub fn signature(sig: &Sig) -> String {
    let mut s = String::new();
    s.push_str(sig.name);
    s.push('(');
    if let Some(params) = sig.params {
        let mut pos: Vec<&Param> = params.iter().filter(|p| p.pos.is_some()).collect();
        pos.sort_by_key(|p| p.pos);
        let named: Vec<&Param> = params.iter().filter(|p| p.pos.is_none()).collect();
        let a: Vec<String> = pos.iter().copied().map(param_str).collect();
        let b: Vec<String> = named.iter().copied().map(param_str).collect();
        s.push_str(&a.join(", "));
        if !b.is_empty() {
            if !a.is_empty() {
                s.push_str("; ");
            }
            s.push_str(&b.join(", "));
        }
    }
    s.push_str(") -> ");
    s.push_str(sig.ret.name());
    s
}

/// All module names of the registry, sorted.
pub fn modules() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = REGISTRY.iter().map(|s| s.module).collect();
    v.sort_unstable();
    v.dedup();
    v
}

fn module_matches(module: &str, topic: &str) -> bool {
    module == topic || module.strip_prefix("std::") == Some(topic)
}

fn select(topic: Option<&str>) -> Result<Vec<&'static Sig>, String> {
    let mut sel: Vec<&'static Sig> = REGISTRY
        .iter()
        .filter(|s| topic.is_none_or(|t| module_matches(s.module, t)))
        .collect();
    if sel.is_empty() {
        return Err(format!(
            "unknown topic `{}` (expected one of: {})",
            topic.unwrap_or(""),
            modules().join(", ")
        ));
    }
    sel.sort_by_key(|s| s.module);
    Ok(sel)
}

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c if u32::from(c) < 0x20 => {
                let _ = write!(o, "\\u{:04x}", u32::from(c));
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn params_json(sig: &Sig) -> String {
    let mut o = String::from("[");
    if let Some(ps) = sig.params {
        for (i, p) in ps.iter().enumerate() {
            if i > 0 {
                o.push(',');
            }
            let pos = p.pos.map_or_else(|| "null".to_string(), |n| n.to_string());
            let def = p.default.map_or_else(|| "null".to_string(), esc);
            let _ = write!(
                o,
                "{{\"name\":{},\"kind\":{},\"pos\":{},\"required\":{},\"default\":{}}}",
                esc(p.name),
                esc(p.kind.name()),
                pos,
                p.default.is_none(),
                def
            );
        }
    }
    o.push(']');
    o
}

/// The registry as JSON (`sloth builtins --json`, `sloth docs --format json`).
pub fn registry_json(topic: Option<&str>) -> Result<String, String> {
    let sel = select(topic)?;
    let mut o = String::from("{\"builtins\":[");
    for (i, sig) in sel.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        let _ = write!(
            o,
            "{{\"name\":{},\"visibility\":\"{}\",\"module\":{},\"ret\":{},\"signature\":{},\"doc\":{},\"example\":{},\"params\":{},\"overloads\":[",
            esc(sig.name),
            visibility(sig.name).as_str(),
            esc(sig.module),
            esc(sig.ret.name()),
            esc(&signature(sig)),
            esc(sig.doc()),
            esc(sig.example()),
            params_json(sig)
        );
        let mut first = true;
        for alt in ALT_SIGS.iter().filter(|a| a.name == sig.name) {
            if !first {
                o.push(',');
            }
            first = false;
            let _ = write!(
                o,
                "{{\"signature\":{},\"params\":{}}}",
                esc(&signature(alt)),
                params_json(alt)
            );
        }
        o.push_str("]}");
    }
    o.push_str("]}");
    Ok(o)
}

/// The reference as Markdown, grouped by module (`sloth docs`).
pub fn registry_markdown(topic: Option<&str>) -> Result<String, String> {
    let sel = select(topic)?;
    let mut o = String::from("# Sloth builtin reference\n");
    let mut cur = "";
    // D-59: tre sezioni, nell'ordine visible, internal, deprecated.
    let mut sel = sel;
    let rank = |s: &Sig| match visibility(s.name) {
        Visibility::Visible => 0,
        Visibility::Internal => 1,
        Visibility::Deprecated => 2,
    };
    sel.sort_by_key(|s| (rank(s), s.module));
    let mut section = 0;
    for sig in sel {
        if rank(sig) != section {
            section = rank(sig);
            cur = "";
            let title = if section == 1 {
                "Internal (lowering targets)"
            } else {
                "Deprecated (SLO-D0001)"
            };
            let _ = write!(o, "\n# {title}\n");
        }
        if sig.module != cur {
            cur = sig.module;
            let _ = write!(o, "\n## {cur}\n");
        }
        let _ = write!(
            o,
            "\n### {}\n\n`{}`\n\n{}\n",
            sig.name,
            signature(sig),
            sig.doc()
        );
        if let Some(params) = sig.params {
            if !params.is_empty() {
                o.push('\n');
            }
            for p in params {
                let how = match p.pos {
                    Some(n) => format!("positional {n}"),
                    None => "named only".to_string(),
                };
                let need = match p.default {
                    Some(d) => format!("default {d}"),
                    None => "required".to_string(),
                };
                let _ = writeln!(o, "- `{}`: {}, {}, {}", p.name, p.kind.name(), how, need);
            }
        }
        for alt in ALT_SIGS.iter().filter(|a| a.name == sig.name) {
            let _ = write!(o, "\nOverload: `{}`\n", signature(alt));
        }
        let _ = write!(o, "\n```sloth\n{}\n```\n", sig.example());
    }
    Ok(o)
}

/// `(name, description, example expression)` for every builtin of `REGISTRY`.
pub static DOCS: &[(&str, &str, &str)] = &[
    // std::core
    (
        "abs",
        "Absolute value of a number or quantity.",
        r#"abs(-3mm)"#,
    ),
    ("sign", "Sign of a number: -1, 0 or 1.", r#"sign(-2)"#),
    (
        "concat",
        "Concatenates two lists.",
        r#"concat([1, 2], [3])"#,
    ),
    (
        "map",
        "Applies a function to every element: map(l, f). f is a fn, a builtin or its name as a string.",
        r#"map([1, -2], "abs")"#,
    ),
    (
        "filter",
        "Keeps the elements for which the predicate f returns true: filter(l, f).",
        r#"filter([1, 2, 3], "my_pred")"#,
    ),
    (
        "fold",
        "Left fold: fold(l, init, f) calls f(acc, element) for each element.",
        r#"fold([1, 5, 3], 0, "max")"#,
    ),
    (
        "flatten",
        "Flattens a list of lists by one level; non-list elements are kept.",
        r#"flatten([[1, 2], [3]])"#,
    ),
    (
        "zip",
        "List of [a, b] pairs, truncated to the shorter list.",
        r#"zip([1, 2, 3], [4, 5])"#,
    ),
    (
        "enumerate",
        "List of [index, element] pairs, index from 0.",
        r#"enumerate([5, 6])"#,
    ),
    (
        "sort",
        "Sorts numbers of the same dimension ascending (desc: true for descending).",
        r#"sort([3mm, 1mm, 2mm])"#,
    ),
    (
        "polar",
        "Vec2 from radius and Angle: [r*cos(a), r*sin(a)].",
        r#"polar(5mm, 45deg)"#,
    ),
    (
        "cylindrical",
        "Vec3 from radius, Angle and height: [r*cos(a), r*sin(a), z].",
        r#"cylindrical(5mm, 45deg, 2mm)"#,
    ),
    (
        "min",
        "Smaller of two values of the same dimension, or of a list (min(list)).",
        r#"min(2mm, 5mm)"#,
    ),
    (
        "max",
        "Larger of two values of the same dimension, or of a list (max(list)).",
        r#"max(2mm, 5mm)"#,
    ),
    (
        "clamp",
        "Limit a value to the range lo..hi.",
        r#"clamp(12mm, 0mm, 10mm)"#,
    ),
    ("sqrt", "Square root.", r#"sqrt(16)"#),
    ("pow", "Raise x to an integer power n.", r#"pow(2, 3)"#),
    (
        "sin",
        "Sine of an angle (the argument needs `deg` or `rad`).",
        r#"sin(30deg)"#,
    ),
    (
        "cos",
        "Cosine of an angle (the argument needs `deg` or `rad`).",
        r#"cos(60deg)"#,
    ),
    (
        "tan",
        "Tangent of an angle (the argument needs `deg` or `rad`).",
        r#"tan(45deg)"#,
    ),
    ("asin", "Arc sine; returns an Angle.", r#"asin(0.5)"#),
    ("acos", "Arc cosine; returns an Angle.", r#"acos(0.5)"#),
    ("atan", "Arc tangent; returns an Angle.", r#"atan(1)"#),
    (
        "atan2",
        "Angle of the point (x, y) from the +X axis.",
        r#"atan2(1mm, 1mm)"#,
    ),
    (
        "floor",
        "Round down to an integer (drops the unit).",
        r#"floor(2.5)"#,
    ),
    (
        "ceil",
        "Round up to an integer (drops the unit).",
        r#"ceil(2.5)"#,
    ),
    (
        "round",
        "Round to the nearest integer (drops the unit).",
        r#"round(2.5)"#,
    ),
    (
        "round_to",
        "Round a value to a multiple of step.",
        r#"round_to(12.34mm, 0.1mm)"#,
    ),
    (
        "lerp",
        "Linear interpolation between a and b at t in 0..1.",
        r#"lerp(0mm, 10mm, 0.5)"#,
    ),
    (
        "range",
        "List from start up to (excluding) stop. `range(stop)` and `range(start, stop)` default to start = 0 and step = 1 (unitless values only; with a unit, step is required).",
        r#"range(5)"#,
    ),
    (
        "linspace",
        "List of count evenly spaced values from start to stop (inclusive).",
        r#"linspace(0mm, 10mm, 5)"#,
    ),
    (
        "len",
        "Number of elements of a list.",
        r#"len([1, 2, 3, 4])"#,
    ),
    (
        "sum",
        "Sum of the elements of a list.",
        r#"sum([1, 2, 3, 4])"#,
    ),
    (
        "reverse",
        "List in reverse order.",
        r#"reverse([1, 2, 3, 4])"#,
    ),
    (
        "slice",
        "Sub-list from index from (inclusive) to index to (exclusive). On a solid it cuts a Shape2 section.",
        r#"slice([1, 2, 3, 4], 1, 3)"#,
    ),
    (
        "rand",
        "Deterministic pseudo-random number in [0, 1) from a seed and an index.",
        r#"rand(1, 0)"#,
    ),
    ("str", "Convert a value to text.", r#"str(5)"#),
    ("vec2", "Build a 2D vector.", r#"vec2(1mm, 2mm)"#),
    ("vec3", "Build a 3D vector.", r#"vec3(1mm, 2mm, 3mm)"#),
    (
        "dot",
        "Dot product of two vectors.",
        r#"dot([1mm, 0mm, 0mm], [0mm, 1mm, 0mm])"#,
    ),
    (
        "cross",
        "Cross product of two 3D vectors.",
        r#"cross([1mm, 0mm, 0mm], [0mm, 1mm, 0mm])"#,
    ),
    ("norm", "Length of a vector.", r#"norm([3mm, 4mm, 0mm])"#),
    (
        "normalize",
        "Unit vector with the same direction (dimensionless).",
        r#"normalize([3mm, 4mm, 0mm])"#,
    ),
    (
        "distance",
        "Distance between two points.",
        r#"distance([0mm, 0mm, 0mm], [3mm, 4mm, 0mm])"#,
    ),
    (
        "angle_between",
        "Angle between two vectors.",
        r#"angle_between([1mm, 0mm, 0mm], [0mm, 1mm, 0mm])"#,
    ),
    // std::shapes
    (
        "box",
        "Axis-aligned box; size is a Vec3 or a Length (cube). Default align is bottom.",
        r#"box([20mm, 10mm, 5mm], align: "center")"#,
    ),
    (
        "cylinder",
        "Cylinder or cone along Z; give d or r (never both); d2/r2 set the top for a cone.",
        r#"cylinder(h: 10mm, d: 5mm)"#,
    ),
    (
        "sphere",
        "Sphere; give d or r (never both).",
        r#"sphere(d: 10mm)"#,
    ),
    (
        "rgb",
        "Color from integer channels 0-255 (alpha `a` defaults to 255).",
        r#"paint(box(size: 10mm), color: rgb(255, 0, 0))"#,
    ),
    (
        "hex",
        "Color from a \"#RRGGBB\" or \"#RRGGBBAA\" string.",
        r##"paint(box(size: 10mm), color: hex("#2288CC"))"##,
    ),
    (
        "paint",
        "Colors a solid or a field; the geometry (and the STL) does not change. The last paint wins. On a field, each triangle of field_to_solid takes the color of the dominant leaf (union: smaller distance, subtraction: the tool color on the cut face).",
        r#"paint(box(size: 10mm), color: rgb(0, 128, 255))"#,
    ),
    (
        "field_cone",
        "Rounded cone: a sphere of radius r1 at `a` and one of radius r2 at `b`, joined by the tangent surface (exact distance). Tapered limbs, tufts, tails. Needs a != b and a distance larger than |r1 - r2|, otherwise E5332.",
        r#"field_to_solid(field_cone(a: [0mm, 0mm, 0mm], b: [0mm, 0mm, 10mm], r1: 4mm, r2: 2mm), cell: 0.5mm)"#,
    ),
    (
        "field_tube",
        "Tube of rounded cones along an open path, one radius per path point (radii) or linear from r to r_end. Returns a Field, so it composes with smooth_union and paint. Each radius step must be smaller than the segment length, otherwise E5332.",
        r#"field_to_solid(field_tube(path([[0mm, 0mm, 0mm], [6mm, 0mm, 10mm], [6mm, 6mm, 20mm]]), radii: [3mm, 2mm, 0.8mm]), cell: 0.5mm)"#,
    ),
    (
        "path_pattern",
        "Copies of a Field at equal arc-length steps along a path (open or closed). With align: true the +z axis of the field follows the path tangent.",
        r#"field_to_solid(path_pattern(field_sphere(r: 3mm), path([[0mm, 0mm, 0mm], [20mm, 0mm, 0mm]]), count: 5), cell: 0.5mm)"#,
    ),
    (
        "scatter",
        "Copies of a Field at pseudo-random positions inside the box min..max. seed is required (deterministic: same seed, same result); yaw: true rotates each copy randomly around z.",
        r#"field_to_solid(scatter(field_sphere(r: 3mm), 4, min: [0mm, 0mm, 0mm], max: [4mm, 4mm, 0mm], seed: 7), cell: 0.5mm)"#,
    ),
    (
        "path_length",
        "Total arc length of a Path2 or Path3.",
        r#"path_length(path([[0mm, 0mm], [3mm, 4mm]]))"#,
    ),
    (
        "point_at",
        "Point along a Path2 or Path3 at normalized arc-length parameter t in [0, 1].",
        r#"point_at(path([[0mm, 0mm], [10mm, 0mm]]), 0.5)"#,
    ),
    (
        "tangent_at",
        "Unit tangent vector along a Path2 or Path3 at normalized arc-length parameter t in [0, 1].",
        r#"tangent_at(path([[0mm, 0mm], [10mm, 0mm]]), 0.5)"#,
    ),
    (
        "resample",
        "Resamples a Path2 or Path3 into `count` equally spaced points by arc length.",
        r#"resample(path([[0mm, 0mm], [10mm, 0mm]]), 5)"#,
    ),
    (
        "trim_path",
        "Extracts the open sub-path between normalized parameters `start` and `end` in [0, 1].",
        r#"trim_path(path([[0mm, 0mm], [10mm, 0mm]]), 0.2, 0.8)"#,
    ),
    (
        "split_path",
        "Splits a path at normalized parameter `t` in (0, 1), returning a list of two open paths.",
        r#"split_path(path([[0mm, 0mm], [10mm, 0mm]]), 0.5)"#,
    ),
    (
        "metaball",
        "Smooth union of spheres at 3D points with uniform `r` or per-point `radii` and blend radius `k`.",
        r#"field_to_solid(metaball([[0mm, 0mm, 0mm], [5mm, 0mm, 0mm]], r: 4mm, k: 2mm), cell: 0.5mm)"#,
    ),
    (
        "skin_path",
        "Organic fused skeleton field from a path or list of paths with radius `r` and junction blend `k`.",
        r#"field_to_solid(skin_path([path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm]]), path([[0mm, 0mm, 6mm], [6mm, 0mm, 12mm]])], r: 2mm), cell: 0.5mm)"#,
    ),
    (
        "field_skeleton",
        "Organic fused skeleton field from a 3D node graph (`nodes`, `radii`, `edges` as `[i, j]` index pairs) with blend `k`.",
        r#"field_to_solid(field_skeleton([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [6mm, 0mm, 14mm]], [3mm, 2mm, 1.2mm], [[0, 1], [1, 2]]), cell: 0.5mm)"#,
    ),
    (
        "curve_deform",
        "Deforms a Field along a 3D path (`Path3`), mapping `axis` (default `Z`) to arc length along the curve.",
        r#"field_to_solid(curve_deform(field_cylinder(r: 2.5mm, h: 12mm), path([[0mm, 0mm, 0mm], [4mm, 0mm, 6mm], [8mm, 0mm, 12mm]])), cell: 0.5mm)"#,
    ),
    (
        "field_ellipsoid",
        "Ellipsoid field centered at the origin; `radii` is a Vec3 of semi-axes (> 0). A unit sphere scaled non-uniformly: exact for sign and meshing, not an exact distance.",
        r#"field_to_solid(field_ellipsoid(radii: [6mm, 4mm, 3mm]), cell: 0.5mm)"#,
    ),
    (
        "paint_where",
        "Colors a field only where the `region` field is <= 0; the geometry does not change (a decal: eyes, mouth, cheeks). Triangles crossing a color edge are split (the surface is unchanged), so the edge is finer than the grid. The outermost paint_where wins.",
        r#"field_to_solid(paint_where(paint(field_sphere(r: 8mm), color: rgb(255, 220, 190)), move(field_sphere(r: 2mm), by: [0mm, -8mm, 0mm]), color: rgb(0, 0, 255)), cell: 1mm)"#,
    ),
    (
        "paint_decal",
        "Projects a 2D `shape` along `frame` onto a `Field` or `Solid` within `depth` (default `2mm`) and paints the covered surface with `color` without changing the geometry.",
        r#"paint_decal(box(size: 10mm), circle(d: 4mm), frame(origin: [0mm, 0mm, 5mm], x: [1, 0, 0], z: [0, 0, 1]), color: rgb(255, 0, 0), depth: 1mm)"#,
    ),
    (
        "gradient",
        "Applies a deterministic Oklab color gradient between `from` and `to` along `axis` (`\"x\"`, `\"y\"`, `\"z\"`, default `\"z\"`) or between `p0` and `p1` on a `Field` or `Solid`.",
        r#"gradient(sphere(d: 10mm), from: rgb(255, 0, 0), to: rgb(0, 0, 255), axis: "z")"#,
    ),
    (
        "paint_by_normal",
        "Paints triangles/surface points of a `Field` or `Solid` whose normal is within `angle` (default `45deg`) of `dir`.",
        r#"paint_by_normal(sphere(d: 10mm), dir: [0, 0, 1], angle: 40deg, color: rgb(255, 255, 255))"#,
    ),
    (
        "paint_cavity",
        "Paints concave creases and cavities of a `Field` or `Solid` exceeding `threshold` (default `0.08`).",
        r#"paint_cavity(field_to_solid(field_sphere(r: 5mm), cell: 0.5mm), color: rgb(40, 30, 30))"#,
    ),
    (
        "paint_curvature",
        "Paints high-curvature regions of a `Field` or `Solid` (`convex: true` for exposed edges, `false` for cavities) exceeding `threshold` (default `0.08`).",
        r#"paint_curvature(box(size: 10mm), color: rgb(230, 230, 230), convex: true)"#,
    ),
    (
        "paint_noise",
        "Maps deterministic 3D value noise at `scale` and `seed` onto an Oklab gradient from `from` to `to` on a `Field` or `Solid`.",
        r#"paint_noise(sphere(d: 12mm), scale: 3mm, seed: 7, from: rgb(80, 50, 30), to: rgb(180, 130, 90))"#,
    ),
    (
        "paint_worley",
        "Maps deterministic 3D Worley cellular noise at `scale` and `seed` onto an Oklab gradient from `from` to `to` on a `Field` or `Solid`.",
        r#"paint_worley(sphere(d: 12mm), scale: 3mm, seed: 7, from: rgb(40, 40, 40), to: rgb(160, 160, 160))"#,
    ),
    (
        "clip",
        "Clips a `Field` against a plane defined by `normal` and `offset` (`keep: \"below\"` keeps `dot(p, normal) <= offset`, `\"above\"` keeps `>= offset`). Preserves finite bounds.",
        r#"field_to_solid(clip(field_sphere(r: 6mm), normal: [0, 0, 1], offset: 0mm, keep: "below"), cell: 0.5mm)"#,
    ),
    (
        "cut_plane",
        "Alias for `clip`: cuts a `Field` along a plane (`normal`, `offset`, `keep`).",
        r#"field_to_solid(cut_plane(field_sphere(r: 6mm), normal: [0, 0, 1], offset: 0mm), cell: 0.5mm)"#,
    ),
    (
        "inflate",
        "Localized inflation of a `Field` where `mask <= 0`, smoothly decaying over `falloff` (default `2mm`).",
        r#"field_to_solid(inflate(field_sphere(r: 6mm), move(field_sphere(r: 2mm), by: [5mm, 0mm, 0mm]), 1.5mm), cell: 0.5mm)"#,
    ),
    (
        "crease",
        "Carves a crisp crease (`depth > 0`) or ridge (`depth < 0`) into a `Field` along the zero-set of `mask` with Gaussian width `width` (default `2mm`).",
        r#"field_to_solid(crease(field_sphere(r: 6mm), field_plane(normal: [0, 0, 1]), 1mm, width: 1.5mm), cell: 0.5mm)"#,
    ),
    (
        "pinch",
        "Alias for `crease`: carves or pinches a `Field` along `mask == 0`.",
        r#"field_to_solid(pinch(field_sphere(r: 6mm), field_plane(normal: [0, 1, 0]), 1mm), cell: 0.5mm)"#,
    ),
    (
        "material",
        "Like paint (solid or field); `name` labels the material (not used by the exporters yet).",
        r##"material(box(size: 10mm), color: hex("#00FF00"), name: "lid")"##,
    ),
    (
        "oklch",
        "Color from OKLCH: lightness l in 0..=1, chroma c >= 0, hue h as an angle (alpha a defaults to 255). Out-of-gamut colors lose chroma until they fit sRGB.",
        r#"paint(box(size: 10mm), color: oklch(0.7, 0.15, 140deg))"#,
    ),
    (
        "mix",
        "Interpolates two colors (t in 0..=1, rounded to 8 bits). space: srgb (default, per channel) or oklab (perceptual).",
        r#"paint(box(size: 10mm), color: mix(rgb(255, 0, 0), rgb(0, 0, 255), 0.5))"#,
    ),
    (
        "palette",
        "Checks a non-empty list of colors and returns it; index it with p[i].",
        r#"palette([rgb(255, 0, 0), rgb(0, 255, 0)])"#,
    ),
    (
        "edges",
        "Selects the sharp edges of a solid (angle between face normals at least `angle`) as a Field of capsules of radius r. Pass it to fillet or chamfer with `edges:`. dir: any, x, y or z keeps edges parallel to an axis; kind: any, convex or concave; within_min/within_max (Vec3, each optional) keep only edges entirely inside that box.",
        r#"field_to_solid(edges(box([10mm, 10mm, 10mm]), dir: "z", r: 1mm), quality: "draft")"#,
    ),
    (
        "faces",
        "Selects the faces of a solid whose normal is within `angle` of `dir` (x, y, z, -x, -y or -z) as a Field, thickened by r. Combine with union, intersection or `-`.",
        r#"field_to_solid(faces(box([10mm, 10mm, 10mm]), dir: "z", r: 1mm), quality: "draft")"#,
    ),
    (
        "smooth",
        "Moves the vertices of the mesh toward the average of their neighbours: iterations passes (default 10) with weight lambda in (0, 1] (default 0.5). method taubin (default) alternates a compensating step so the solid does not shrink; laplace shrinks it. Topology and colours are kept; sharp edges round off. Refine first for a smooth result on coarse meshes.",
        r#"smooth(refine(box([10mm, 10mm, 10mm], align: "center"), max_edge: 2mm), iterations: 8)"#,
    ),
    (
        "simplify",
        "Reduces the triangle count by merging the vertices that fall in the same cell of a grid of side tolerance (each cluster becomes its average). Fails with E5332 when the result would no longer be a valid solid: use a smaller tolerance.",
        r#"simplify(refine(box([10mm, 10mm, 10mm], align: "center"), max_edge: 1mm), tolerance: 2.5mm)"#,
    ),
    (
        "remesh",
        "Rebuilds the surface on a regular grid (signed-distance field and back): uniform triangles, small details lost. quality (draft|normal|fine) or cell, never both.",
        r#"remesh(sphere(d: 10mm), quality: "draft")"#,
    ),
    (
        "refine",
        "Subdivides the mesh edges longer than max_edge (exact midpoints, conforming, deterministic). The shape does not change: it prepares a solid for coordinate deformations. Triangle count grows roughly with (size / max_edge)^2.",
        r#"refine(box(10mm), max_edge: 2mm)"#,
    ),
    (
        "chamfer",
        "Cuts a flat bevel of size c on the convex sharp edges (all edges of at least 30deg, or those given with `edges:`, or lying on the faces given with `faces:`). Computed in the field domain, so corners are approximate.",
        r#"chamfer(box([10mm, 10mm, 10mm]), c: 1mm, quality: "draft")"#,
    ),
    (
        "field_sphere",
        "Implicit sphere field (SDF); turn it into a solid with field_to_solid. Give d or r (never both).",
        r#"field_to_solid(field_sphere(r: 5mm), quality: "draft")"#,
    ),
    (
        "field_box",
        "Implicit box field (SDF) centered at the origin; round rounds the edges (at most half the smallest side). Move it with move(f, by: Vec3).",
        r#"field_to_solid(field_box([10mm, 6mm, 4mm], round: 1mm), quality: "draft")"#,
    ),
    (
        "field_cylinder",
        "Implicit cylinder field centered at the origin, height h along axis (x|y|z, default z). Give d or r (never both).",
        r#"field_to_solid(field_cylinder(10mm, r: 3mm, axis: "x"), quality: "draft")"#,
    ),
    (
        "field_torus",
        "Implicit torus field around axis (x|y|z, default z); major is the ring radius, minor the tube radius (minor < major).",
        r#"field_to_solid(field_torus(8mm, 2mm), quality: "draft")"#,
    ),
    (
        "field_capsule",
        "Implicit capsule field: the segment from a to b thickened by r (or d).",
        r#"field_to_solid(field_capsule([0mm, 0mm, 0mm], [10mm, 0mm, 0mm], r: 2mm), quality: "draft")"#,
    ),
    (
        "field_plane",
        "Half-space field: negative on the side opposite to normal, at distance offset from the origin. Unbounded: combine it with a bounded field through intersection (or `-`) before field_to_solid. Only the direction of normal matters.",
        r#"field_to_solid(intersection([field_box([10mm, 10mm, 10mm]), field_plane([0mm, 0mm, 1mm])]), quality: "draft")"#,
    ),
    (
        "field_noise",
        "Unbounded value-noise field: amp * noise(p / scale) - bias, seed is required. The surface sits where noise = bias / amp, so amp only matters with a non-zero bias. Intersect or subtract it with a bounded field before field_to_solid.",
        r#"field_to_solid(intersection([field_box([10mm, 10mm, 10mm]), field_noise(3mm, seed: 1, bias: 0.2mm)]), quality: "draft")"#,
    ),
    (
        "field_worley",
        "Unbounded cellular field: spheres of radius r around one random point per cell of size scale (seed is required, nearest point searched in the 27 neighbouring cells). Subtract it from a bounded field for a porous body.",
        r#"field_to_solid(field_box([10mm, 10mm, 10mm]) - (field_worley(4mm, seed: 1, r: 1.2mm)), quality: "draft")"#,
    ),
    (
        "twist",
        "Twists a solid about an axis: the cross-section rotates by angle for every over of length along axis (default z), measured from the centre. center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.",
        r#"twist(box([6mm, 6mm, 20mm]), angle: 90deg, over: 20mm, center: [3mm, 3mm, 0mm], quality: "draft")"#,
    ),
    (
        "taper",
        "Scales the cross-section linearly along axis (default z): scale 1 at the centre, scale_end (> 0, a plain number) at distance over. center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.",
        r#"taper(box([10mm, 10mm, 20mm]), scale_end: 0.5, over: 20mm, center: [5mm, 5mm, 0mm], quality: "draft")"#,
    ),
    (
        "bend",
        "Bends a solid along axis (default z) into an arc of angle per over of length, curving toward the toward axis (default x, or y when axis is x). The arc centre is at distance over/angle; the solid must stay inside it (E5332 otherwise). center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.",
        r#"bend(box([6mm, 6mm, 20mm]), angle: 45deg, over: 20mm, quality: "draft")"#,
    ),
    (
        "draft",
        "Draft angle on the walls: offsets the surface by tan(angle) * (t - pivot) along axis (default z), so vertical walls lean by angle. pivot defaults to the lowest point of the solid; abs(angle) < 79deg. Grid-limited: quality (draft|normal|fine) or cell, never both.",
        r#"draft(box([10mm, 10mm, 10mm]), angle: 5deg, quality: "draft")"#,
    ),
    (
        "shear",
        "Shears a solid: points move along the along axis by tan(angle) per unit of the axis coordinate (default axis z, along x), zero at the centre. Volume is preserved. center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.",
        r#"shear(box([10mm, 10mm, 20mm]), angle: 20deg, quality: "draft")"#,
    ),
    (
        "ffd",
        "Free-form deformation: moves a grid of control points and deforms the solid (or field) with them. grid is a list [x][y][z] of Vec3 offsets, with 2 to 32 points per axis (x slowest, z fastest); the grid spans bounds (a BBox or [min, max]), by default the bounding box of s, and offsets are interpolated trilinearly and held constant outside it. All-zero offsets are the identity. Grid-limited on a solid: quality (draft|normal|fine) or cell, never both.",
        r#"ffd(box([10mm, 10mm, 10mm]), grid: [[[[0mm, 0mm, 0mm], [0mm, 0mm, 2mm]], [[0mm, 0mm, 0mm], [0mm, 0mm, 2mm]]], [[[0mm, 0mm, 0mm], [0mm, 0mm, 0mm]], [[0mm, 0mm, 0mm], [0mm, 0mm, 0mm]]]], quality: "draft")"#,
    ),
    (
        "warp",
        "Deforms a solid (or field) with your own function: f takes a point (Vec3 in mm) and returns the displacement (Vec3 of lengths). f is sampled on a grid (default 5 points per axis, or an Int, or [nx, ny, nz], 2 to 32 each) over bounds (default: bounding box of s) and the displacements are interpolated trilinearly, so the result is deterministic and smooth but only as detailed as the grid. Grid-limited on a solid: quality (draft|normal|fine) or cell, never both.",
        r#"warp(box([10mm, 10mm, 20mm]), |p| [0mm, 0mm, p.x * 0.1], grid: 4, quality: "draft")"#,
    ),
    (
        "armature",
        "Validates a skeleton and returns it as a record with a bones list. bones is a list of records {a: Vec3, b: Vec3, name?: Str} (rest segment of each bone) or a list of at least two points, which becomes a chain of bones between consecutive points. At most 256 bones; names must be unique. Use it as the arm argument of pose.",
        r#"armature([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]])"#,
    ),
    (
        "pose",
        "Poses a solid (or field) with a skeleton. arm is an armature (or a bones list); pose is a list with one transform per bone, or a record keyed by bone name (bones not named stay at rest). A transform is a record {rotate?: Vec3 of angles, move?: Vec3, pivot?: Vec3}: rotation (Rz*Ry*Rx, as rotate) about pivot, default the start of the bone, then move. Each point follows the bones near it, weighted by distance from the bone segment within falloff (default: mean bone length). All-rest poses are the identity. Grid-limited on a solid: quality (draft|normal|fine) or cell, never both.",
        r#"pose(box([6mm, 6mm, 30mm]), armature([[3mm, 3mm, 0mm], [3mm, 3mm, 15mm], [3mm, 3mm, 30mm]]), [{rotate: [0deg, 0deg, 0deg]}, {rotate: [0deg, 30deg, 0deg]}], falloff: 8mm, quality: "draft")"#,
    ),
    (
        "wave",
        "Ripples a solid: points move along the along axis by amp * sin(2 pi t / period), with t the coordinate along axis (default z, along x) measured from the centre. center is a Vec3 or the text auto (bounding-box centre); the default is the origin. Grid-limited: quality (draft|normal|fine) or cell, never both.",
        r#"wave(box([6mm, 6mm, 30mm]), amp: 1mm, period: 10mm, quality: "draft")"#,
    ),
    (
        "smooth_intersection",
        "Smooth intersection of two fields; k is the blend radius. The result is never larger than the plain intersection.",
        r#"field_to_solid(smooth_intersection(field_box([10mm, 10mm, 10mm]), field_sphere(r: 6mm), k: 3mm), quality: "draft")"#,
    ),
    (
        "smooth_difference",
        "Smooth difference a minus b of two fields; k is the blend radius. The result is never larger than the plain difference (a - b).",
        r#"field_to_solid(smooth_difference(field_box([10mm, 10mm, 10mm]), field_sphere(r: 4mm), k: 2mm), quality: "draft")"#,
    ),
    (
        "smooth_union",
        "Smooth union of two fields; k is the blend radius. Move a field with move(f, by: Vec3).",
        r#"field_to_solid(smooth_union(field_sphere(r: 5mm), move(field_sphere(r: 5mm), by: [6mm, 0mm, 0mm]), k: 3mm), quality: "draft")"#,
    ),
    (
        "field_from_solid",
        "Signed distance field of a closed solid; combine it with smooth_union and turn it back into a solid with field_to_solid.",
        r#"field_to_solid(field_from_solid(sphere(d: 10mm)), quality: "draft")"#,
    ),
    (
        "field_to_solid",
        "Extract the solid of a field. quality (draft|normal|fine) sets the grid from the field bbox; cell sets it explicitly (never both).",
        r#"field_to_solid(field_sphere(r: 5mm), quality: "draft")"#,
    ),
    (
        "blend",
        "Smooth union of two solids; r is the blend distance (k of smooth_union). Sharp edges are rounded to the grid cell: quality (draft|normal|fine) or cell, never both.",
        r#"blend(sphere(d: 10mm), move(sphere(d: 10mm), by: [8mm, 0mm, 0mm]), r: 3mm, quality: "draft")"#,
    ),
    (
        "grow",
        "Expand a solid by `by` in every direction (rounded corners, grid-limited); quality (draft|normal|fine) or cell, never both.",
        r#"grow(sphere(d: 10mm), by: 1mm, quality: "draft")"#,
    ),
    (
        "shrink",
        "Shrink a solid by `by` in every direction (inverse of grow); quality or cell, never both.",
        r#"shrink(sphere(d: 10mm), by: 1mm, quality: "draft")"#,
    ),
    (
        "thicken",
        "Band of thickness `t` along the surface of a solid: side \"outer\" (default) is only the layer added outside it (grow minus the solid), \"inner\" is the inner shell, \"both\" is a band centred on the surface; quality or cell, never both.",
        r#"thicken(sphere(d: 10mm), t: 1mm, side: "inner", quality: "draft")"#,
    ),
    (
        "fillet",
        "Round every edge of a solid with radius r (global, grid-limited, two or four field passes): kind convex (default) rounds outer edges, concave fills inner ones, both does both; details thinner than 2r vanish in convex. With `faces:` (a `faces(...)` field) only the sharp edges lying on those faces are rounded; not together with `edges:`. quality or cell, never both.",
        r#"fillet(box([10mm, 10mm, 10mm]), r: 1mm, kind: "convex", quality: "draft")"#,
    ),
    (
        "variable_fillet",
        "Round the convex edges with a radius that changes linearly from r_start to r_end between the heights from and to along axis (constant outside). Variable-radius opening of the solid, limited to the edges selected with `edges:`. Details thinner than 2r vanish. quality or cell, never both.",
        r#"variable_fillet(box([10mm, 10mm, 10mm]), 0.5mm, 2mm, from: 0mm, to: 10mm, cell: 0.5mm)"#,
    ),
    (
        "patch",
        "Builds a closed thickened surface solid from either 4 boundary Path3 curves (Coons patch) or a 2D grid of 3D control points (Bezier surface).",
        r#"patch([path([[0mm, 0mm, 0mm], [10mm, 0mm, 0mm]]), path([[0mm, 10mm, 0mm], [10mm, 10mm, 2mm]]), path([[0mm, 0mm, 0mm], [0mm, 10mm, 0mm]]), path([[10mm, 0mm, 0mm], [10mm, 10mm, 2mm]])], thickness: 1mm)"#,
    ),
    (
        "thread",
        "Builds a parametric ISO trapezoidal helical thread solid (external screw or internal cutter when `internal: true`).",
        r#"thread(8mm, pitch: 1.25mm, length: 10mm)"#,
    ),
    (
        "panel_cut",
        "Carves a crisp beveled seam groove along a Path3 on a Field or Solid.",
        r#"panel_cut(box(20mm), path([[-10mm, 0mm, 20mm], [10mm, 0mm, 20mm]]), width: 1mm, depth: 0.6mm, bevel: 0.3mm, cell: 0.5mm)"#,
    ),
    (
        "groove_along",
        "Alias of `panel_cut`: carves a beveled seam groove along a Path3 on a Field or Solid.",
        r#"groove_along(box(20mm), path([[-10mm, 0mm, 20mm], [10mm, 0mm, 20mm]]), width: 1mm, depth: 0.6mm, cell: 0.5mm)"#,
    ),
    (
        "emboss",
        "Raises a 2D Shape2 relief onto a Field or Solid surface using a projection Frame.",
        r#"emboss(box(20mm), circle(d: 8mm), frame: frame([0mm, 0mm, 20mm]), depth: 0.8mm, cell: 0.5mm)"#,
    ),
    (
        "engrave",
        "Carves a 2D Shape2 recess into a Field or Solid surface using a projection Frame.",
        r#"engrave(box(20mm), circle(d: 8mm), frame: frame([0mm, 0mm, 20mm]), depth: 0.8mm, cell: 0.5mm)"#,
    ),
    (
        "heightmap",
        "Builds a closed solid relief plate from a PNG/PGM image path or a 2D numeric matrix (values in 0..1).",
        r#"heightmap([[0.0, 0.5, 0.0], [0.5, 1.0, 0.5], [0.0, 0.5, 0.0]], width: 20mm, depth: 3mm, base: 1.5mm)"#,
    ),
    (
        "stamp",
        "Projects a heightmap (PNG/PGM file or 2D numeric matrix) onto a Field or Solid using a Frame, with optional tiling.",
        r#"stamp(box(20mm), [[0.0, 1.0], [1.0, 0.0]], frame: frame([0mm, 0mm, 20mm]), width: 8mm, depth: 0.8mm, cell: 0.5mm)"#,
    ),
    (
        "lattice",
        "Fill a solid with a TPMS lattice: kind is \"gyroid\" (default), \"schwarz-p\" or \"diamond\"; period is the cell size, thickness the approximate wall (exact on average, thinner or thicker locally); quality or cell set the grid (use a grid finer than thickness).",
        r#"lattice(box(20mm), period: 8mm, thickness: 1.5mm, quality: "normal")"#,
    ),
    (
        "displace",
        "Roughen a solid with value noise: amp is the amplitude, scale the feature size, seed is required and makes the result reproducible.",
        r#"displace(sphere(d: 10mm), amp: 0.5mm, scale: 3mm, seed: 1, quality: "draft")"#,
    ),
    (
        "torus",
        "Torus with 0 < minor_r < major_r.",
        r#"torus(10mm, 2mm)"#,
    ),
    (
        "capsule",
        "Cylinder with hemispherical caps; total height h >= 2r.",
        r#"capsule(h: 20mm, d: 6mm)"#,
    ),
    (
        "polyhedron",
        "Closed solid from vertices and triangle (or polygon) faces given as index lists.",
        r#"polyhedron([[0mm, 0mm, 0mm], [10mm, 0mm, 0mm], [0mm, 10mm, 0mm], [0mm, 0mm, 10mm]], [[0, 2, 1], [0, 1, 3], [1, 2, 3], [0, 3, 2]])"#,
    ),
    (
        "mesh",
        "Import a closed STL or OBJ file (path relative to the .sloth file) as a solid.",
        r#"mesh("part.stl", scale: 1, unit: "mm")"#,
    ),
    (
        "rect",
        "Rectangle profile; size is a Vec2 or a Length; r rounds the corners.",
        r#"rect([20mm, 10mm], r: 2mm)"#,
    ),
    (
        "circle",
        "Circle profile; give d or r (never both).",
        r#"circle(d: 10mm)"#,
    ),
    (
        "ellipse",
        "Ellipse profile: ellipse([a, b]) takes total sizes, ellipse(rx, ry) takes radii.",
        r#"ellipse([20mm, 10mm])"#,
    ),
    (
        "ngon",
        "Regular polygon with n >= 3 sides; give d or r (never both).",
        r#"ngon(6, d: 10mm)"#,
    ),
    (
        "polygon",
        "Polygon profile from a list of Vec2 points, with optional holes.",
        r#"polygon([[0mm, 0mm], [10mm, 0mm], [5mm, 8mm]])"#,
    ),
    (
        "slot2d",
        "Stadium-shaped 2D slot; the longer side decides the orientation.",
        r#"slot2d(20mm, 6mm)"#,
    ),
    // std::ops
    (
        "union",
        "Union of a non-empty list of solids or profiles.",
        r#"union([box(10mm), move(box(10mm), by: [5mm, 0mm, 0mm])])"#,
    ),
    (
        "intersection",
        "Intersection of a non-empty list of solids or profiles.",
        r#"intersection([box(10mm), move(box(10mm), by: [5mm, 0mm, 0mm])])"#,
    ),
    (
        "hull",
        "Convex hull of a non-empty list of solids, of 2D profiles (Shape2) or of 3D points (Vec3<Length>).",
        r#"hull([[0mm, 0mm, 0mm], [10mm, 0mm, 0mm], [0mm, 10mm, 0mm], [0mm, 0mm, 10mm]])"#,
    ),
    (
        "path",
        "Polyline path from Vec2 or Vec3 points.",
        r#"path([[0mm, 0mm], [10mm, 0mm], [10mm, 10mm]])"#,
    ),
    (
        "spline",
        "Smooth Catmull-Rom path through the given points.",
        r#"spline([[0mm, 0mm], [10mm, 5mm], [20mm, 0mm]], segments: 12)"#,
    ),
    (
        "arc",
        "2D circular arc of radius r spanning angle.",
        r#"arc(10mm, 90deg)"#,
    ),
    (
        "helix",
        "3D helix around Z, starting at [r, 0, 0].",
        r#"helix(5mm, 3mm, 2)"#,
    ),
    (
        "offset_path",
        "Offset a 2D or 3D path sideways by delta (positive = left of travel); join selects \"miter\" (default), \"bevel\", or \"round\" (with optional segments). For Path3, up sets the plane normal (auto-detected if omitted).",
        r#"offset_path(path([[0mm, 0mm], [10mm, 0mm], [10mm, 10mm]]), 2mm, join: "round")"#,
    ),
    (
        "sweep",
        "Sweep a 2D profile along a path, optionally twisting and scaling. A closed path gives a ring without end caps: twist must then be a multiple of 360deg and scale 1. With guide (an open path, offset from the start of the path) the profile is scaled so its distance from the path follows the rail.",
        r#"sweep(circle(d: 6mm), spline([[0mm, 0mm, 0mm], [10mm, 0mm, 10mm], [20mm, 0mm, 10mm], [30mm, 0mm, 0mm]], segments: 16))"#,
    ),
    (
        "pipe",
        "Sweep a circle along an open or closed path (d or r). With r_end (open path only) the radius changes linearly along the arc length from r to r_end: a tapered tube for tails, tufts, limbs. The change |r_end - r| must be smaller than the path length, otherwise E5332. Optional cell sets the field resolution.",
        r#"pipe(spline([[0mm, 0mm, 0mm], [6mm, 0mm, 10mm], [6mm, 6mm, 20mm]]), r: 3mm, r_end: 0.8mm)"#,
    ),
    (
        "loft",
        "Blend 2D sections along +Z; give the total height h or one level per section with at. With guide (an open path) the sections are scaled to follow the rail.",
        r#"loft([circle(d: 40mm), circle(d: 24mm)], h: 30mm)"#,
    ),
    (
        "cutter",
        "Turn a solid into a void tool to be subtracted.",
        r#"cutter(cylinder(h: 5mm, d: 3mm))"#,
    ),
    (
        "move",
        "Translate a solid (by: Vec3) or a profile (by: Vec2).",
        r#"move(box(10mm), by: [5mm, 0mm, 0mm])"#,
    ),
    (
        "rotate",
        "Rotate a solid by three angles about x, y, z (or a profile by one angle).",
        r#"rotate(box(10mm), by: [0deg, 0deg, 45deg])"#,
    ),
    (
        "rotate_about",
        "Rotate a solid by angle about an axis through an optional pivot.",
        r#"rotate_about(box(10mm), 45deg, [0, 0, 1])"#,
    ),
    (
        "scale",
        "Scale a solid or profile by a positive factor or vector.",
        r#"scale(box(10mm), 2)"#,
    ),
    (
        "mirror",
        "Mirror a solid across the plane with the given normal; the plane goes through the origin unless offset (a distance along the normal) is given. Anchors are mirrored too.",
        r#"mirror(box(10mm), [1, 0, 0])"#,
    ),
    (
        "symmetric",
        "Union of a solid with its mirror image across the x, y or z plane (through the origin, or at distance offset along that axis).",
        r#"symmetric(move(box(5mm), by: [10mm, 0mm, 0mm]), axis: "x")"#,
    ),
    (
        "split",
        "Keeps one half of a solid, cut by the plane axis = offset: the part above it (side: \"above\", default) or below it. A plane beyond the kept side returns the solid unchanged; beyond the other side is an error. Anchors are not recomputed.",
        r#"split(box(10mm, align: "center"), 2mm)"#,
    ),
    (
        "section",
        "Cross-section of a solid at the plane axis = offset, as a Shape2. 2D coordinates: z gives (x, y), x gives (y, z), y gives (z, x).",
        r#"extrude(section(box(10mm, align: "center"), 0mm), 2mm)"#,
    ),
    (
        "to_frame",
        "Place a solid into a coordinate frame.",
        r#"to_frame(box(10mm), anchor(box(10mm), "top"))"#,
    ),
    (
        "bbox",
        "Bounding box with .min, .max, .size and .center.",
        r#"bbox(box(10mm))"#,
    ),
    (
        "anchor",
        "Named anchor of a solid as a Frame (face or point, e.g. \"top\").",
        r#"anchor(box(10mm), "top")"#,
    ),
    (
        "with_anchor",
        "Add a custom named anchor to a solid.",
        r#"with_anchor(box(10mm), "tip", frame([0mm, 0mm, 10mm]))"#,
    ),
    (
        "frame",
        "Coordinate frame from an origin and optional x and z directions.",
        r#"frame([0mm, 0mm, 5mm])"#,
    ),
    (
        "shift",
        "Move a frame by a vector.",
        r#"shift(frame([0mm, 0mm, 0mm]), [1mm, 0mm, 0mm])"#,
    ),
    (
        "attach",
        "Attach a child solid to a frame of a parent (from selects the child anchor).",
        r#"attach(box(5mm), anchor(box(10mm), "top"))"#,
    ),
    (
        "anchors",
        "List the custom named anchors defined on a solid or field (sorted).",
        r#"anchors(with_anchor(box(10mm), "tip", frame([0mm, 0mm, 10mm])))"#,
    ),
    (
        "has_anchor",
        "Check whether a solid or field has a named custom anchor or valid bbox anchor token.",
        r#"has_anchor(box(10mm), "top")"#,
    ),
    (
        "ground",
        "Move a solid or field along Z so its bounding-box minimum rests at z (default 0mm).",
        r#"ground(move(box(10mm), by: [0mm, 0mm, 5mm]))"#,
    ),
    (
        "place_on",
        "Place a child solid or field onto a target solid or field using their anchors (default from: \"bottom\", to: \"top\").",
        r#"place_on(cylinder(h: 8mm, d: 4mm), box(10mm))"#,
    ),
    (
        "rotate_to",
        "Rotate a solid or field by the shortest arc aligning direction `from` to `to` (optionally around `about`).",
        r#"rotate_to(cylinder(h: 10mm, d: 4mm), [0, 0, 1], [1, 0, 0])"#,
    ),
    (
        "look_at",
        "Orient a solid or field around its bounding-box center so its `forward` direction (default [0, 1, 0]) points toward `target`.",
        r#"look_at(box([4mm, 10mm, 4mm]), [10mm, 10mm, 0mm])"#,
    ),
    (
        "offset",
        "Grow or shrink by delta. A 2D profile takes join (miter, bevel or round); a solid behaves like grow (delta > 0) or shrink (delta < 0) and takes quality or cell, no join; a 2D path behaves like offset_path.",
        r#"offset(rect([10mm, 10mm]), 1mm, join: "round")"#,
    ),
    (
        "round2",
        "Round the corners of a 2D profile with radius r.",
        r#"round2(rect([10mm, 10mm]), 2mm)"#,
    ),
    (
        "fillet2d",
        "Rounds every corner of a 2D Shape2 with radius `r` and `segments` arc segments.",
        r#"fillet2d(rect([10mm, 10mm]), 2mm, segments: 8)"#,
    ),
    (
        "chamfer2d",
        "Chamfers every corner of a 2D Shape2 by distance `c`.",
        r#"chamfer2d(rect([10mm, 10mm]), 2mm)"#,
    ),
    (
        "minkowski2d",
        "2D Minkowski sum of two Shape2 regions.",
        r#"minkowski2d(rect([10mm, 10mm]), circle(d: 4mm))"#,
    ),
    (
        "voronoi2d",
        "2D Voronoi wall network (or cells when `cells: true`) clipped to `bounds`, from explicit `points` or deterministic `count`/`seed`.",
        r#"voronoi2d(rect([20mm, 20mm]), count: 8, seed: 3, wall: 1.5mm)"#,
    ),
    (
        "hatch",
        "2D linear or cross-hatch pattern clipped to `shape`.",
        r#"hatch(rect([20mm, 20mm]), spacing: 4mm, angle: 45deg, width: 1mm)"#,
    ),
    (
        "svg_path",
        "Parses an SVG path `d` string (M/L/H/V/C/S/Q/Z, relative & absolute) into a Path2.",
        r#"svg_path("M 0 0 L 10 0 L 10 10 Z")"#,
    ),
    (
        "text2d",
        "Deterministic vector stroke font rendering of `text` into a 2D Shape2 for extrude, emboss, or engrave.",
        r#"text2d("SLOTH", size: 8mm, align: "center")"#,
    ),
    (
        "extrude",
        "Extrude a profile along +Z by h, optionally with twist and scale.",
        r#"extrude(rect([10mm, 10mm]), 5mm)"#,
    ),
    (
        "revolve",
        "Revolve a profile around the Z axis (default full turn).",
        r#"revolve(polygon([[0mm, 0mm], [5mm, 0mm], [5mm, 10mm], [0mm, 10mm]]))"#,
    ),
    (
        "project",
        "Shadow of a solid on a plane as a 2D profile.",
        r#"project(box(10mm))"#,
    ),
    (
        "trim",
        "Cut a solid with a plane (a Frame, or a normal with an offset).",
        r#"trim(box(10mm), normal: [0, 0, 1], offset: 5mm)"#,
    ),
    // std::features
    (
        "hole",
        "Cylindrical void tool of diameter d and given depth.",
        r#"hole(4mm, 10mm)"#,
    ),
    (
        "slot",
        "Oblong void tool of width w and length l.",
        r#"slot(4mm, 10mm, 5mm)"#,
    ),
    (
        "pocket",
        "Rectangular or profile-shaped void tool of given depth.",
        r#"pocket([10mm, 5mm], 2mm)"#,
    ),
    (
        "counterbore",
        "Hole with a cylindrical recess for a screw head.",
        r#"counterbore(3mm, 10mm, 6mm, 3mm)"#,
    ),
    (
        "countersink",
        "Hole with a conical recess for a flat screw head.",
        r#"countersink(3mm, 10mm, 6mm)"#,
    ),
    (
        "drill",
        "Subtract a hole from a target at a frame; the hole goes along -z of the frame.",
        r#"drill(box(20mm), anchor(box(20mm), "top"), 4mm, depth: 5mm)"#,
    ),
    (
        "hole_at",
        "Subtract vertical holes from the top of a solid at `[x, y]` points (through-hole when `depth` is omitted; `sloth 2.0;` `.hole(...)`).",
        r#"hole_at(box(20mm), d: 4mm, at: [[0mm, 0mm]])"#,
    ),
    (
        "cut_at",
        "Subtract a void cutter from a target at a frame.",
        r#"cut_at(box(20mm), cutter(cylinder(h: 5mm, d: 4mm)), anchor(box(20mm), "top"))"#,
    ),
    (
        "standoff",
        "Cylindrical standoff with an optional screw hole.",
        r#"standoff(8mm, 6mm, hole_d: 3mm)"#,
    ),
    (
        "rib",
        "Stiffening rib along X with optional taper.",
        r#"rib(20mm, 10mm, 2mm)"#,
    ),
    (
        "rounded_box",
        "Box with rounded edges of radius r.",
        r#"rounded_box([20mm, 10mm, 5mm], 2mm)"#,
    ),
    (
        "chamfer_box",
        "Box with chamfered edges of size c.",
        r#"chamfer_box([20mm, 10mm, 5mm], 1mm)"#,
    ),
    (
        "hollow",
        "Hollow out a solid with the given wall; open selects an open face (bbox method, prismatic shapes). method: \"offset\" gives a uniform wall for any shape (open is not supported); quality or cell set the grid.",
        r#"hollow(box(20mm), 2mm, open: "top")"#,
    ),
    (
        "separate_components",
        "Splits a Solid into a List<Solid> of its disconnected mesh components, sorted deterministically.",
        r#"separate_components(union([box(6mm), move(box(6mm), by: [12mm, 0mm, 0mm])]))"#,
    ),
    (
        "fill_hole",
        "Caps every boundary edge loop of a Solid mesh.",
        r#"fill_hole(box(10mm))"#,
    ),
    (
        "cap",
        "Alias of `fill_hole`: caps open boundary loops of a Solid mesh.",
        r#"cap(box(10mm))"#,
    ),
    (
        "repair_mesh",
        "Welds near-duplicate vertices, removes degenerate/duplicate triangles, caps holes, and fixes winding.",
        r#"repair_mesh(box(10mm))"#,
    ),
    (
        "bridge",
        "Connects two face selections or 3D points (`face_a`, `face_b`) on a Solid with a smooth continuous tube bridge.",
        r#"bridge(union([box([6mm, 6mm, 6mm]), move(box([6mm, 6mm, 6mm]), by: [14mm, 0mm, 0mm])]), [3mm, 0mm, 3mm], [11mm, 0mm, 3mm], r: 2mm)"#,
    ),
    (
        "wrap",
        "Watertight SDF shrinkwrap around a Solid with optional `offset`.",
        r#"wrap(box(10mm), offset: 0.5mm, cell: 0.6mm)"#,
    ),
    (
        "minkowski",
        "3D Minkowski sum of two Solids via SDF dilation.",
        r#"minkowski(box(8mm), sphere(d: 3mm), cell: 0.6mm)"#,
    ),
    (
        "mate_coaxial",
        "Aligns a Solid coaxially from frame `from` to frame `to` with optional axial `offset`.",
        r#"mate_coaxial(cylinder(d: 6mm, h: 10mm), frame([0mm, 0mm, 0mm]), frame([10mm, 0mm, 5mm]))"#,
    ),
    (
        "mate_coplanar",
        "Mates a Solid planarly from frame `from` onto frame `to` (flipped face-to-face by default) with optional `gap`.",
        r#"mate_coplanar(box(10mm), frame([0mm, 0mm, 10mm]), frame([0mm, 0mm, 10mm]), gap: 0.2mm)"#,
    ),
    (
        "check_interferences",
        "Checks pairwise volumetric collisions among a list of Solids above `tolerance`, returning records `{ a, b, volume }`.",
        r#"check_interferences([box(10mm), move(box(10mm), by: [5mm, 0mm, 0mm])])"#,
    ),
    // std::pattern
    (
        "linear_pattern",
        "Repeat a solid count times with a step vector.",
        r#"linear_pattern(cylinder(h: 5mm, d: 3mm), 4, [10mm, 0mm, 0mm])"#,
    ),
    (
        "grid_pattern",
        "Repeat a solid on an nx by ny grid with spacing dx, dy.",
        r#"grid_pattern(cylinder(h: 5mm, d: 3mm), 3, 2, 10mm, 10mm)"#,
    ),
    (
        "hex_pattern",
        "Repeat a Solid or Field on an nx by ny hexagonal honeycomb grid with spacing.",
        r#"hex_pattern(cylinder(h: 5mm, d: 3mm), 3, 3, 6mm)"#,
    ),
    (
        "spherical_pattern",
        "Repeat a Solid or Field on a deterministic Fibonacci sphere of radius `r`.",
        r#"spherical_pattern(sphere(d: 3mm), 12, r: 8mm)"#,
    ),
    (
        "scatter_surface",
        "Deterministic Poisson-disk surface sampling on a Solid or Field, returning a List<Frame>.",
        r#"scatter_surface(box(12mm), 6, seed: 7, min_dist: 2mm)"#,
    ),
    (
        "surface_pattern",
        "Samples `count` frames on `target` surface and places `item` (Solid or Field) at each frame.",
        r#"surface_pattern(box(12mm), sphere(d: 3mm), 6, seed: 7, min_dist: 2mm)"#,
    ),
    (
        "polar_pattern",
        "Repeat a solid count times around an axis.",
        r#"polar_pattern(move(cylinder(h: 5mm, d: 3mm), by: [10mm, 0mm, 0mm]), 6)"#,
    ),
    // std::measure
    ("volume", "Volume of a solid.", r#"volume(box(10mm))"#),
    (
        "area",
        "Area of a profile or surface area of a solid.",
        r#"area(rect([10mm, 10mm]))"#,
    ),
    (
        "mass",
        "Mass of a solid from the process density.",
        r#"mass(box(10mm))"#,
    ),
    (
        "center_of_mass",
        "Center of mass of a solid.",
        r#"center_of_mass(box(10mm))"#,
    ),
    (
        "min_distance",
        "Smallest distance between two solids.",
        r#"min_distance(box(10mm), move(box(10mm), by: [20mm, 0mm, 0mm]))"#,
    ),
    (
        "overlap_volume",
        "Volume shared by two solids.",
        r#"overlap_volume(box(10mm), move(box(10mm), by: [5mm, 0mm, 0mm]))"#,
    ),
    (
        "no_overlap",
        "True when two solids do not intersect.",
        r#"no_overlap(box(10mm), move(box(10mm), by: [20mm, 0mm, 0mm]))"#,
    ),
    (
        "contains",
        "True when the outer solid contains the inner one.",
        r#"contains(box(20mm), box(5mm))"#,
    ),
    (
        "component_count",
        "Number of disjoint connected components of a solid.",
        r#"component_count(box(10mm))"#,
    ),
    // std::tolerance
    (
        "tol",
        "Dimension with tolerance: tol(nominal, plus, minus) or tol(nominal, pm:).",
        r#"tol(10mm, 0.1mm, 0.1mm)"#,
    ),
    (
        "fit_gap",
        "Clearance gap of a named fit (none, press, snug, slide, loose, free).",
        r#"fit_gap("slide")"#,
    ),
    (
        "hole_comp",
        "Hole compensation of the current process.",
        r#"hole_comp()"#,
    ),
    (
        "process_capability",
        "Process capability of the current process.",
        r#"process_capability()"#,
    ),
    (
        "in_tol",
        "True when a value lies within the tolerance of a Dim.",
        r#"in_tol(10mm, tol(10mm, pm: 0.1mm))"#,
    ),
    (
        "target",
        "Target value of a Dim as a Length.",
        r#"target(tol(10mm, pm: 0.1mm))"#,
    ),
    // std::fasteners (needs `use std::fasteners::*;`)
    (
        "fastener",
        "Dimensions of a metric fastener as a record (.d, .tap_d, ...).",
        r#"fastener("M3")"#,
    ),
    (
        "screw_hole",
        "Screw clearance hole, optionally with a counterbore or countersink head.",
        r#"screw_hole("M3", depth: 5mm)"#,
    ),
    (
        "nut_trap",
        "Hexagonal pocket that holds a nut.",
        r#"nut_trap("M3")"#,
    ),
    (
        "heat_insert_hole",
        "Hole sized for a heat-set insert.",
        r#"heat_insert_hole("M3")"#,
    ),
    // std::enclosure (needs `use std::enclosure::*;`)
    (
        "box_with_lid",
        "Enclosure with lid; returns a record with .base, .lid and .lid_closed.",
        r#"box_with_lid(inner: [60mm, 40mm, 20mm])"#,
    ),
    (
        "instances",
        "Places copies of a Field or Solid onto each Frame in a list (optional smooth-union radius k).",
        r#"instances(sphere(r: 2mm), [frame(origin: [0mm, 0mm, 0mm]), frame(origin: [10mm, 0mm, 0mm])])"#,
    ),
    (
        "closest_point",
        "Closest point and signed distance from a 3D point to a Solid or Field.",
        r#"closest_point(sphere(r: 10mm), [15mm, 0mm, 0mm])"#,
    ),
    (
        "distance_between",
        "Minimum Euclidean distance between two Solids or Fields.",
        r#"distance_between(sphere(r: 5mm), move(sphere(r: 5mm), by: [20mm, 0mm, 0mm]))"#,
    ),
    (
        "intersects",
        "Returns true if two Solids or Fields overlap in space.",
        r#"intersects(sphere(r: 6mm), move(sphere(r: 6mm), by: [10mm, 0mm, 0mm]))"#,
    ),
    (
        "ray_cast",
        "Casts a ray against a Solid or Field and returns hit point, normal, and distance.",
        r#"ray_cast(sphere(r: 10mm), origin: [-20mm, 0mm, 0mm], dir: [1, 0, 0])"#,
    ),
    (
        "section_area",
        "Cross-sectional area of a Solid or Field sliced by a plane at z or an axis.",
        r#"section_area(cylinder(d: 10mm, h: 20mm), z: 5mm)"#,
    ),
    (
        "min_wall",
        "Minimum wall thickness measurement of a Solid or Field.",
        r#"min_wall(hollow(box(20mm), 2mm))"#,
    ),
    (
        "project_path",
        "Projects a 2D/3D path onto the surface of a Solid or Field.",
        r#"project_path(path([[0mm, 0mm, 20mm], [5mm, 0mm, 20mm]]), sphere(r: 15mm))"#,
    ),
    (
        "inertia_tensor",
        "Computes mass, center of mass, and inertia tensor of a Solid.",
        r#"inertia_tensor(box([10mm, 10mm, 10mm]))"#,
    ),
    (
        "balance_check",
        "Checks whether a Solid's center of mass projects inside its support footprint.",
        r#"balance_check(box([20mm, 20mm, 10mm]))"#,
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_builtin_has_doc_and_example() {
        let mut missing = Vec::new();
        for sig in REGISTRY {
            if sig.doc().trim().is_empty()
                || sig.example().trim().is_empty()
                || !sig.example().contains(sig.name)
            {
                missing.push(sig.name);
            }
        }
        assert!(missing.is_empty(), "missing or invalid docs: {missing:?}");
    }

    #[test]
    fn docs_have_no_orphans_or_duplicates() {
        let names: BTreeSet<&str> = REGISTRY.iter().map(|s| s.name).collect();
        let mut seen = BTreeSet::new();
        for (name, _, _) in DOCS {
            assert!(names.contains(name), "DOCS: `{name}` is not in REGISTRY");
            assert!(seen.insert(*name), "DOCS: duplicate `{name}`");
        }
    }

    #[test]
    fn json_and_markdown_cover_the_registry() {
        let json = registry_json(None).unwrap();
        assert!(json.starts_with("{\"builtins\":["));
        let md = registry_markdown(None).unwrap();
        for sig in REGISTRY {
            assert!(
                json.contains(&format!("\"name\":\"{}\"", sig.name)),
                "{}",
                sig.name
            );
            assert!(md.contains(&format!("### {}\n", sig.name)), "{}", sig.name);
        }
    }

    #[test]
    fn topics_resolve() {
        assert!(registry_markdown(Some("core")).is_ok());
        assert!(registry_markdown(Some("std::shapes")).is_ok());
        assert!(registry_json(Some("nope")).is_err());
        assert!(signature(crate::find("cylinder").unwrap()).starts_with("cylinder(h: Length"));
    }
}
