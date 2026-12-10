// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-36: ogni parametro opzionale dichiarato nel registro deve cambiare il risultato.
//! Ogni caso: (etichetta, espressione base, espressione con il parametro).
//! Un caso che fallisce = firma sbagliata, parametro ignorato o valore alternativo mal scelto.

use sloth_core::{BuildOptions, build_source};

const CASES: &[(&str, &str, &str)] = &[
    (
        "field_tube.radii",
        r#"field_to_solid(field_tube(path([[0mm, 0mm, 0mm], [8mm, 0mm, 6mm], [8mm, 8mm, 12mm]]), r: 3mm), cell: 0.5mm)"#,
        r#"field_to_solid(field_tube(path([[0mm, 0mm, 0mm], [8mm, 0mm, 6mm], [8mm, 8mm, 12mm]]), radii: [3mm, 2mm, 1mm]), cell: 0.5mm)"#,
    ),
    (
        "field_tube.r",
        r#"field_to_solid(field_tube(path([[0mm, 0mm, 0mm], [8mm, 0mm, 6mm], [8mm, 8mm, 12mm]]), radii: [3mm, 3mm, 3mm]), cell: 0.5mm)"#,
        r#"field_to_solid(field_tube(path([[0mm, 0mm, 0mm], [8mm, 0mm, 6mm], [8mm, 8mm, 12mm]]), r: 2mm), cell: 0.5mm)"#,
    ),
    (
        "field_tube.r_end",
        r#"field_to_solid(field_tube(path([[0mm, 0mm, 0mm], [8mm, 0mm, 6mm], [8mm, 8mm, 12mm]]), r: 3mm), cell: 0.5mm)"#,
        r#"field_to_solid(field_tube(path([[0mm, 0mm, 0mm], [8mm, 0mm, 6mm], [8mm, 8mm, 12mm]]), r: 3mm, r_end: 1.5mm), cell: 0.5mm)"#,
    ),
    (
        "field_tube.k",
        r#"field_to_solid(field_tube(path([[0mm, 0mm, 0mm], [8mm, 0mm, 6mm], [8mm, 8mm, 12mm]]), r: 3mm), cell: 0.5mm)"#,
        r#"field_to_solid(field_tube(path([[0mm, 0mm, 0mm], [8mm, 0mm, 6mm], [8mm, 8mm, 12mm]]), r: 3mm, k: 3mm), cell: 0.5mm)"#,
    ),
    (
        "path_pattern.align",
        r#"field_to_solid(path_pattern(field_cone(a: [0mm, 0mm, 0mm], b: [0mm, 0mm, 6mm], r1: 3mm, r2: 1mm), path([[0mm, 0mm, 0mm], [20mm, 0mm, 0mm]]), count: 6), cell: 0.5mm)"#,
        r#"field_to_solid(path_pattern(field_cone(a: [0mm, 0mm, 0mm], b: [0mm, 0mm, 6mm], r1: 3mm, r2: 1mm), path([[0mm, 0mm, 0mm], [20mm, 0mm, 0mm]]), count: 6, align: true), cell: 0.5mm)"#,
    ),
    (
        "path_pattern.k",
        r#"field_to_solid(path_pattern(field_cone(a: [0mm, 0mm, 0mm], b: [0mm, 0mm, 6mm], r1: 3mm, r2: 1mm), path([[0mm, 0mm, 0mm], [20mm, 0mm, 0mm]]), count: 6), cell: 0.5mm)"#,
        r#"field_to_solid(path_pattern(field_cone(a: [0mm, 0mm, 0mm], b: [0mm, 0mm, 6mm], r1: 3mm, r2: 1mm), path([[0mm, 0mm, 0mm], [20mm, 0mm, 0mm]]), count: 6, k: 2mm), cell: 0.5mm)"#,
    ),
    (
        "scatter.yaw",
        r#"field_to_solid(scatter(field_ellipsoid(radii: [4mm, 2mm, 2mm]), 4, min: [0mm, 0mm, 0mm], max: [4mm, 4mm, 0mm], seed: 5), cell: 0.5mm)"#,
        r#"field_to_solid(scatter(field_ellipsoid(radii: [4mm, 2mm, 2mm]), 4, min: [0mm, 0mm, 0mm], max: [4mm, 4mm, 0mm], seed: 5, yaw: true), cell: 0.5mm)"#,
    ),
    (
        "scatter.k",
        r#"field_to_solid(scatter(field_ellipsoid(radii: [4mm, 2mm, 2mm]), 4, min: [0mm, 0mm, 0mm], max: [4mm, 4mm, 0mm], seed: 5), cell: 0.5mm)"#,
        r#"field_to_solid(scatter(field_ellipsoid(radii: [4mm, 2mm, 2mm]), 4, min: [0mm, 0mm, 0mm], max: [4mm, 4mm, 0mm], seed: 5, k: 2mm), cell: 0.5mm)"#,
    ),
    (
        "pipe.r_end",
        r#"pipe(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), r: 3mm)"#,
        r#"pipe(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), r: 3mm, r_end: 1mm, cell: 0.5mm)"#,
    ),
    (
        "pipe.cell",
        r#"pipe(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), r: 3mm, r_end: 1mm, cell: 1mm)"#,
        r#"pipe(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), r: 3mm, r_end: 1mm, cell: 0.5mm)"#,
    ),
    (
        "patch.thickness",
        r#"patch([path([[0mm, 0mm, 0mm], [10mm, 0mm, 0mm]]), path([[0mm, 10mm, 0mm], [10mm, 10mm, 2mm]]), path([[0mm, 0mm, 0mm], [0mm, 10mm, 0mm]]), path([[10mm, 0mm, 0mm], [10mm, 10mm, 2mm]])], thickness: 1mm)"#,
        r#"patch([path([[0mm, 0mm, 0mm], [10mm, 0mm, 0mm]]), path([[0mm, 10mm, 0mm], [10mm, 10mm, 2mm]]), path([[0mm, 0mm, 0mm], [0mm, 10mm, 0mm]]), path([[10mm, 0mm, 0mm], [10mm, 10mm, 2mm]])], thickness: 2.5mm)"#,
    ),
    (
        "patch.u_steps",
        r#"patch([path([[0mm, 0mm, 0mm], [10mm, 0mm, 0mm]]), path([[0mm, 10mm, 0mm], [10mm, 10mm, 2mm]]), path([[0mm, 0mm, 0mm], [0mm, 10mm, 0mm]]), path([[10mm, 0mm, 0mm], [10mm, 10mm, 2mm]])], u_steps: 3)"#,
        r#"patch([path([[0mm, 0mm, 0mm], [10mm, 0mm, 0mm]]), path([[0mm, 10mm, 0mm], [10mm, 10mm, 2mm]]), path([[0mm, 0mm, 0mm], [0mm, 10mm, 0mm]]), path([[10mm, 0mm, 0mm], [10mm, 10mm, 2mm]])], u_steps: 12)"#,
    ),
    (
        "patch.v_steps",
        r#"patch([path([[0mm, 0mm, 0mm], [10mm, 0mm, 0mm]]), path([[0mm, 10mm, 0mm], [10mm, 10mm, 2mm]]), path([[0mm, 0mm, 0mm], [0mm, 10mm, 0mm]]), path([[10mm, 0mm, 0mm], [10mm, 10mm, 2mm]])], v_steps: 3)"#,
        r#"patch([path([[0mm, 0mm, 0mm], [10mm, 0mm, 0mm]]), path([[0mm, 10mm, 0mm], [10mm, 10mm, 2mm]]), path([[0mm, 0mm, 0mm], [0mm, 10mm, 0mm]]), path([[10mm, 0mm, 0mm], [10mm, 10mm, 2mm]])], v_steps: 12)"#,
    ),
    (
        "thread.pitch",
        r#"thread(8mm, pitch: 1mm)"#,
        r#"thread(8mm, pitch: 2mm)"#,
    ),
    (
        "thread.length",
        r#"thread(8mm, length: 6mm)"#,
        r#"thread(8mm, length: 12mm)"#,
    ),
    (
        "thread.depth",
        r#"thread(8mm, depth: 0.4mm)"#,
        r#"thread(8mm, depth: 1.0mm)"#,
    ),
    (
        "thread.internal",
        r#"thread(8mm, internal: false)"#,
        r#"thread(8mm, internal: true)"#,
    ),
    (
        "thread.lead_in",
        r#"thread(8mm, lead_in: 0mm)"#,
        r#"thread(8mm, lead_in: 2mm)"#,
    ),
    (
        "thread.segments",
        r#"thread(8mm, segments: 16)"#,
        r#"thread(8mm, segments: 48)"#,
    ),
    (
        "pipe.quality",
        r#"pipe(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), r: 3mm, r_end: 1mm, quality: "draft")"#,
        r#"pipe(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), r: 3mm, r_end: 1mm, quality: "fine")"#,
    ),
    (
        "pipe.rx",
        r#"pipe(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), rx: 3mm, ry: 2mm)"#,
        r#"pipe(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), rx: 5mm, ry: 2mm)"#,
    ),
    (
        "pipe.ry",
        r#"pipe(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), rx: 3mm, ry: 2mm)"#,
        r#"pipe(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), rx: 3mm, ry: 4mm)"#,
    ),
    (
        "pipe.rx_end",
        r#"pipe(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), rx: 4mm, ry: 2mm, rx_end: 3mm, cell: 0.6mm)"#,
        r#"pipe(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), rx: 4mm, ry: 2mm, rx_end: 1.5mm, cell: 0.6mm)"#,
    ),
    (
        "pipe.ry_end",
        r#"pipe(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), rx: 4mm, ry: 2mm, ry_end: 2mm, cell: 0.6mm)"#,
        r#"pipe(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), rx: 4mm, ry: 2mm, ry_end: 0.8mm, cell: 0.6mm)"#,
    ),
    (
        "field_tube.rx",
        r#"field_to_solid(field_tube(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), rx: 3mm, ry: 1.5mm), cell: 0.6mm)"#,
        r#"field_to_solid(field_tube(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), rx: 5mm, ry: 1.5mm), cell: 0.6mm)"#,
    ),
    (
        "field_tube.ry",
        r#"field_to_solid(field_tube(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), rx: 3mm, ry: 1.5mm), cell: 0.6mm)"#,
        r#"field_to_solid(field_tube(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), rx: 3mm, ry: 3mm), cell: 0.6mm)"#,
    ),
    (
        "field_tube.rx_end",
        r#"field_to_solid(field_tube(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), rx: 4mm, ry: 2mm, rx_end: 3mm), cell: 0.6mm)"#,
        r#"field_to_solid(field_tube(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), rx: 4mm, ry: 2mm, rx_end: 1.2mm), cell: 0.6mm)"#,
    ),
    (
        "field_tube.ry_end",
        r#"field_to_solid(field_tube(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), rx: 4mm, ry: 2mm, ry_end: 2mm), cell: 0.6mm)"#,
        r#"field_to_solid(field_tube(path([[0mm, 0mm, 0mm], [0mm, 0mm, 10mm], [0mm, 0mm, 20mm]]), rx: 4mm, ry: 2mm, ry_end: 0.8mm), cell: 0.6mm)"#,
    ),
    (
        "smooth.iterations",
        r#"smooth(refine(box([10mm, 10mm, 10mm], align: "center"), max_edge: 3mm))"#,
        r#"smooth(refine(box([10mm, 10mm, 10mm], align: "center"), max_edge: 3mm), iterations: 40)"#,
    ),
    (
        "smooth.lambda",
        r#"smooth(refine(box([10mm, 10mm, 10mm], align: "center"), max_edge: 3mm))"#,
        r#"smooth(refine(box([10mm, 10mm, 10mm], align: "center"), max_edge: 3mm), lambda: 0.2)"#,
    ),
    (
        "smooth.method",
        r#"smooth(refine(box([10mm, 10mm, 10mm], align: "center"), max_edge: 3mm))"#,
        r#"smooth(refine(box([10mm, 10mm, 10mm], align: "center"), max_edge: 3mm), method: "laplace")"#,
    ),
    (
        "remesh.quality",
        r#"remesh(sphere(d: 10mm))"#,
        r#"remesh(sphere(d: 10mm), quality: "draft")"#,
    ),
    (
        "remesh.cell",
        r#"remesh(sphere(d: 10mm))"#,
        r#"remesh(sphere(d: 10mm), cell: 0.5mm)"#,
    ),
    (
        "twist.center",
        r#"twist(box([6mm, 4mm, 20mm]), angle: 90deg, over: 20mm, quality: "draft")"#,
        r#"twist(box([6mm, 4mm, 20mm]), angle: 90deg, over: 20mm, center: [3mm, 2mm, 0mm], quality: "draft")"#,
    ),
    (
        "taper.center",
        r#"taper(box([6mm, 4mm, 20mm]), scale_end: 0.5, over: 20mm, quality: "draft")"#,
        r#"taper(box([6mm, 4mm, 20mm]), scale_end: 0.5, over: 20mm, center: [3mm, 2mm, 0mm], quality: "draft")"#,
    ),
    (
        "bend.center",
        r#"bend(box([6mm, 4mm, 20mm]), angle: 60deg, over: 20mm, quality: "draft")"#,
        r#"bend(box([6mm, 4mm, 20mm]), angle: 60deg, over: 20mm, center: [0mm, 0mm, 10mm], quality: "draft")"#,
    ),
    (
        "shear.axis",
        r#"shear(box([6mm, 4mm, 20mm]), angle: 20deg, quality: "draft")"#,
        r#"shear(box([6mm, 4mm, 20mm]), angle: 20deg, axis: "x", quality: "draft")"#,
    ),
    (
        "shear.along",
        r#"shear(box([6mm, 4mm, 20mm]), angle: 20deg, quality: "draft")"#,
        r#"shear(box([6mm, 4mm, 20mm]), angle: 20deg, along: "y", quality: "draft")"#,
    ),
    (
        "shear.center",
        r#"shear(box([6mm, 4mm, 20mm]), angle: 20deg, quality: "draft")"#,
        r#"shear(box([6mm, 4mm, 20mm]), angle: 20deg, center: [0mm, 0mm, 10mm], quality: "draft")"#,
    ),
    (
        "shear.quality",
        r#"shear(box([6mm, 4mm, 20mm]), angle: 20deg)"#,
        r#"shear(box([6mm, 4mm, 20mm]), angle: 20deg, quality: "draft")"#,
    ),
    (
        "shear.cell",
        r#"shear(box([6mm, 4mm, 20mm]), angle: 20deg)"#,
        r#"shear(box([6mm, 4mm, 20mm]), angle: 20deg, cell: 0.5mm)"#,
    ),
    (
        "wave.axis",
        r#"wave(box([6mm, 4mm, 20mm]), amp: 1mm, period: 10mm, quality: "draft")"#,
        r#"wave(box([6mm, 4mm, 20mm]), amp: 1mm, period: 10mm, axis: "x", quality: "draft")"#,
    ),
    (
        "wave.along",
        r#"wave(box([6mm, 4mm, 20mm]), amp: 1mm, period: 10mm, quality: "draft")"#,
        r#"wave(box([6mm, 4mm, 20mm]), amp: 1mm, period: 10mm, along: "y", quality: "draft")"#,
    ),
    (
        "wave.center",
        r#"wave(box([6mm, 4mm, 20mm]), amp: 1mm, period: 10mm, quality: "draft")"#,
        r#"wave(box([6mm, 4mm, 20mm]), amp: 1mm, period: 10mm, center: [0mm, 0mm, 2mm], quality: "draft")"#,
    ),
    (
        "wave.quality",
        r#"wave(box([6mm, 4mm, 20mm]), amp: 1mm, period: 10mm)"#,
        r#"wave(box([6mm, 4mm, 20mm]), amp: 1mm, period: 10mm, quality: "draft")"#,
    ),
    (
        "wave.cell",
        r#"wave(box([6mm, 4mm, 20mm]), amp: 1mm, period: 10mm)"#,
        r#"wave(box([6mm, 4mm, 20mm]), amp: 1mm, period: 10mm, cell: 0.5mm)"#,
    ),
    (
        "twist.center (field)",
        r#"field_to_solid(twist(field_box([6mm, 4mm, 20mm]), angle: 90deg, over: 20mm), quality: "draft")"#,
        r#"field_to_solid(twist(field_box([6mm, 4mm, 20mm]), angle: 90deg, over: 20mm, center: [3mm, 2mm, 0mm]), quality: "draft")"#,
    ),
    (
        "taper.center (field)",
        r#"field_to_solid(taper(field_box([6mm, 4mm, 20mm]), scale_end: 0.5, over: 20mm), quality: "draft")"#,
        r#"field_to_solid(taper(field_box([6mm, 4mm, 20mm]), scale_end: 0.5, over: 20mm, center: [3mm, 2mm, 0mm]), quality: "draft")"#,
    ),
    (
        "bend.center (field)",
        r#"field_to_solid(bend(field_box([6mm, 4mm, 20mm]), angle: 60deg, over: 20mm), quality: "draft")"#,
        r#"field_to_solid(bend(field_box([6mm, 4mm, 20mm]), angle: 60deg, over: 20mm, center: [0mm, 0mm, 10mm]), quality: "draft")"#,
    ),
    (
        "shear.axis (field)",
        r#"field_to_solid(shear(field_box([6mm, 4mm, 20mm]), angle: 20deg), quality: "draft")"#,
        r#"field_to_solid(shear(field_box([6mm, 4mm, 20mm]), angle: 20deg, axis: "x"), quality: "draft")"#,
    ),
    (
        "shear.along (field)",
        r#"field_to_solid(shear(field_box([6mm, 4mm, 20mm]), angle: 20deg), quality: "draft")"#,
        r#"field_to_solid(shear(field_box([6mm, 4mm, 20mm]), angle: 20deg, along: "y"), quality: "draft")"#,
    ),
    (
        "shear.center (field)",
        r#"field_to_solid(shear(field_box([6mm, 4mm, 20mm]), angle: 20deg), quality: "draft")"#,
        r#"field_to_solid(shear(field_box([6mm, 4mm, 20mm]), angle: 20deg, center: [0mm, 0mm, 10mm]), quality: "draft")"#,
    ),
    (
        "wave.axis (field)",
        r#"field_to_solid(wave(field_box([6mm, 4mm, 20mm]), amp: 1mm, period: 10mm), quality: "draft")"#,
        r#"field_to_solid(wave(field_box([6mm, 4mm, 20mm]), amp: 1mm, period: 10mm, axis: "x"), quality: "draft")"#,
    ),
    (
        "wave.along (field)",
        r#"field_to_solid(wave(field_box([6mm, 4mm, 20mm]), amp: 1mm, period: 10mm), quality: "draft")"#,
        r#"field_to_solid(wave(field_box([6mm, 4mm, 20mm]), amp: 1mm, period: 10mm, along: "y"), quality: "draft")"#,
    ),
    (
        "wave.center (field)",
        r#"field_to_solid(wave(field_box([6mm, 4mm, 20mm]), amp: 1mm, period: 10mm), quality: "draft")"#,
        r#"field_to_solid(wave(field_box([6mm, 4mm, 20mm]), amp: 1mm, period: 10mm, center: [0mm, 0mm, 2mm]), quality: "draft")"#,
    ),
    (
        "twist.axis",
        r#"twist(box([6mm, 4mm, 20mm]), angle: 90deg, over: 20mm, quality: "draft")"#,
        r#"twist(box([6mm, 4mm, 20mm]), angle: 90deg, over: 20mm, axis: "x", quality: "draft")"#,
    ),
    (
        "twist.quality",
        r#"twist(box([6mm, 4mm, 20mm]), angle: 90deg, over: 20mm)"#,
        r#"twist(box([6mm, 4mm, 20mm]), angle: 90deg, over: 20mm, quality: "draft")"#,
    ),
    (
        "twist.cell",
        r#"twist(box([6mm, 4mm, 20mm]), angle: 90deg, over: 20mm)"#,
        r#"twist(box([6mm, 4mm, 20mm]), angle: 90deg, over: 20mm, cell: 0.5mm)"#,
    ),
    (
        "taper.axis",
        r#"taper(box([6mm, 4mm, 20mm]), scale_end: 0.5, over: 20mm, quality: "draft")"#,
        r#"taper(box([6mm, 4mm, 20mm]), scale_end: 0.5, over: 20mm, axis: "x", quality: "draft")"#,
    ),
    (
        "taper.quality",
        r#"taper(box([6mm, 4mm, 20mm]), scale_end: 0.5, over: 20mm)"#,
        r#"taper(box([6mm, 4mm, 20mm]), scale_end: 0.5, over: 20mm, quality: "draft")"#,
    ),
    (
        "taper.cell",
        r#"taper(box([6mm, 4mm, 20mm]), scale_end: 0.5, over: 20mm)"#,
        r#"taper(box([6mm, 4mm, 20mm]), scale_end: 0.5, over: 20mm, cell: 0.5mm)"#,
    ),
    (
        "bend.axis",
        r#"bend(box([6mm, 4mm, 20mm]), angle: 60deg, over: 20mm, quality: "draft")"#,
        r#"bend(box([6mm, 4mm, 20mm]), angle: 60deg, over: 20mm, axis: "x", quality: "draft")"#,
    ),
    (
        "bend.toward",
        r#"bend(box([6mm, 4mm, 20mm]), angle: 60deg, over: 20mm, quality: "draft")"#,
        r#"bend(box([6mm, 4mm, 20mm]), angle: 60deg, over: 20mm, toward: "y", quality: "draft")"#,
    ),
    (
        "bend.quality",
        r#"bend(box([6mm, 4mm, 20mm]), angle: 60deg, over: 20mm)"#,
        r#"bend(box([6mm, 4mm, 20mm]), angle: 60deg, over: 20mm, quality: "draft")"#,
    ),
    (
        "bend.cell",
        r#"bend(box([6mm, 4mm, 20mm]), angle: 60deg, over: 20mm)"#,
        r#"bend(box([6mm, 4mm, 20mm]), angle: 60deg, over: 20mm, cell: 0.5mm)"#,
    ),
    (
        "draft.axis",
        r#"draft(box([6mm, 4mm, 20mm]), angle: 5deg, quality: "draft")"#,
        r#"draft(box([6mm, 4mm, 20mm]), angle: 5deg, axis: "x", quality: "draft")"#,
    ),
    (
        "draft.pivot",
        r#"draft(box([6mm, 4mm, 20mm]), angle: 5deg, quality: "draft")"#,
        r#"draft(box([6mm, 4mm, 20mm]), angle: 5deg, pivot: 5mm, quality: "draft")"#,
    ),
    (
        "draft.quality",
        r#"draft(box([6mm, 4mm, 20mm]), angle: 5deg)"#,
        r#"draft(box([6mm, 4mm, 20mm]), angle: 5deg, quality: "draft")"#,
    ),
    (
        "draft.cell",
        r#"draft(box([6mm, 4mm, 20mm]), angle: 5deg)"#,
        r#"draft(box([6mm, 4mm, 20mm]), angle: 5deg, cell: 0.5mm)"#,
    ),
    (
        "twist.axis (field)",
        r#"field_to_solid(twist(field_box([6mm, 4mm, 20mm]), angle: 90deg, over: 20mm), quality: "draft")"#,
        r#"field_to_solid(twist(field_box([6mm, 4mm, 20mm]), angle: 90deg, over: 20mm, axis: "x"), quality: "draft")"#,
    ),
    (
        "taper.axis (field)",
        r#"field_to_solid(taper(field_box([6mm, 4mm, 20mm]), scale_end: 0.5, over: 20mm), quality: "draft")"#,
        r#"field_to_solid(taper(field_box([6mm, 4mm, 20mm]), scale_end: 0.5, over: 20mm, axis: "x"), quality: "draft")"#,
    ),
    (
        "bend.axis (field)",
        r#"field_to_solid(bend(field_box([6mm, 4mm, 20mm]), angle: 60deg, over: 20mm), quality: "draft")"#,
        r#"field_to_solid(bend(field_box([6mm, 4mm, 20mm]), angle: 60deg, over: 20mm, axis: "x"), quality: "draft")"#,
    ),
    (
        "bend.toward (field)",
        r#"field_to_solid(bend(field_box([6mm, 4mm, 20mm]), angle: 60deg, over: 20mm), quality: "draft")"#,
        r#"field_to_solid(bend(field_box([6mm, 4mm, 20mm]), angle: 60deg, over: 20mm, toward: "y"), quality: "draft")"#,
    ),
    (
        "field_to_solid.quality",
        r#"field_to_solid(field_sphere(r: 5mm))"#,
        r#"field_to_solid(field_sphere(r: 5mm), quality: "draft")"#,
    ),
    (
        "field_to_solid.cell",
        r#"field_to_solid(field_sphere(r: 5mm))"#,
        r#"field_to_solid(field_sphere(r: 5mm), cell: 0.5mm)"#,
    ),
    (
        "field_sphere.r",
        r#"field_to_solid(field_sphere(d: 10mm))"#,
        r#"field_to_solid(field_sphere(r: 4mm))"#,
    ),
    (
        "field_box.round",
        r#"field_to_solid(field_box([10mm, 10mm, 10mm]), quality: "draft")"#,
        r#"field_to_solid(field_box([10mm, 10mm, 10mm], round: 3mm), quality: "draft")"#,
    ),
    (
        "field_cylinder.axis",
        r#"field_to_solid(field_cylinder(12mm, r: 3mm), quality: "draft")"#,
        r#"field_to_solid(field_cylinder(12mm, r: 3mm, axis: "x"), quality: "draft")"#,
    ),
    (
        "field_torus.axis",
        r#"field_to_solid(field_torus(8mm, 2mm), quality: "draft")"#,
        r#"field_to_solid(field_torus(8mm, 2mm, axis: "x"), quality: "draft")"#,
    ),
    (
        "field_capsule.r",
        r#"field_to_solid(field_capsule([0mm, 0mm, 0mm], [10mm, 0mm, 0mm], r: 2mm), quality: "draft")"#,
        r#"field_to_solid(field_capsule([0mm, 0mm, 0mm], [10mm, 0mm, 0mm], d: 6mm), quality: "draft")"#,
    ),
    (
        "field_plane.offset",
        r#"field_to_solid(intersection([field_box([10mm, 10mm, 10mm]), field_plane([0mm, 0mm, 1mm])]), quality: "draft")"#,
        r#"field_to_solid(intersection([field_box([10mm, 10mm, 10mm]), field_plane([0mm, 0mm, 1mm], offset: 2mm)]), quality: "draft")"#,
    ),
    (
        "field_noise.amp",
        r#"field_to_solid(intersection([field_box([10mm, 10mm, 10mm]), field_noise(3mm, seed: 1, bias: 0.3mm)]), quality: "draft")"#,
        r#"field_to_solid(intersection([field_box([10mm, 10mm, 10mm]), field_noise(3mm, seed: 1, amp: 2mm, bias: 0.3mm)]), quality: "draft")"#,
    ),
    (
        "field_noise.bias",
        r#"field_to_solid(intersection([field_box([10mm, 10mm, 10mm]), field_noise(3mm, seed: 1)]), quality: "draft")"#,
        r#"field_to_solid(intersection([field_box([10mm, 10mm, 10mm]), field_noise(3mm, seed: 1, bias: 0.3mm)]), quality: "draft")"#,
    ),
    (
        "field_noise.seed",
        r#"field_to_solid(intersection([field_box([10mm, 10mm, 10mm]), field_noise(3mm, seed: 1)]), quality: "draft")"#,
        r#"field_to_solid(intersection([field_box([10mm, 10mm, 10mm]), field_noise(3mm, seed: 2)]), quality: "draft")"#,
    ),
    (
        "field_worley.r",
        r#"field_to_solid(field_box([10mm, 10mm, 10mm]) - (field_worley(4mm, seed: 1, r: 1mm)), quality: "draft")"#,
        r#"field_to_solid(field_box([10mm, 10mm, 10mm]) - (field_worley(4mm, seed: 1, r: 1.5mm)), quality: "draft")"#,
    ),
    (
        "linear_pattern.step (field)",
        r#"field_to_solid(linear_pattern(field_sphere(r: 2mm), count: 3, step: [6mm, 0mm, 0mm]), quality: "draft")"#,
        r#"field_to_solid(linear_pattern(field_sphere(r: 2mm), count: 3, step: [0mm, 6mm, 0mm]), quality: "draft")"#,
    ),
    (
        "symmetric.axis (field)",
        r#"field_to_solid(symmetric(move(field_sphere(r: 2mm), by: [3mm, 0mm, 0mm])), quality: "draft")"#,
        r#"field_to_solid(symmetric(move(field_sphere(r: 2mm), by: [3mm, 0mm, 0mm]), axis: "y"), quality: "draft")"#,
    ),
    (
        "symmetric.offset (field)",
        r#"field_to_solid(symmetric(move(field_sphere(r: 2mm), by: [3mm, 0mm, 0mm])), quality: "draft")"#,
        r#"field_to_solid(symmetric(move(field_sphere(r: 2mm), by: [3mm, 0mm, 0mm]), offset: 1mm), quality: "draft")"#,
    ),
    (
        "lattice.thickness_end",
        r#"lattice(box(10mm), period: 5mm, thickness: 1mm, quality: "draft")"#,
        r#"lattice(box(10mm), period: 5mm, thickness: 1mm, thickness_end: 2mm, grade_from: 0mm, grade_to: 10mm, quality: "draft")"#,
    ),
    (
        "lattice.grade_axis",
        r#"lattice(box(10mm), period: 5mm, thickness: 1mm, thickness_end: 2mm, grade_from: 0mm, grade_to: 10mm, quality: "draft")"#,
        r#"lattice(box(10mm), period: 5mm, thickness: 1mm, thickness_end: 2mm, grade_axis: "x", grade_from: 0mm, grade_to: 10mm, quality: "draft")"#,
    ),
    (
        "lattice.grade_from",
        r#"lattice(box(10mm), period: 5mm, thickness: 1mm, thickness_end: 2mm, grade_from: 0mm, grade_to: 10mm, quality: "draft")"#,
        r#"lattice(box(10mm), period: 5mm, thickness: 1mm, thickness_end: 2mm, grade_from: 5mm, grade_to: 10mm, quality: "draft")"#,
    ),
    (
        "lattice.grade_to",
        r#"lattice(box(10mm), period: 5mm, thickness: 1mm, thickness_end: 2mm, grade_from: 0mm, grade_to: 10mm, quality: "draft")"#,
        r#"lattice(box(10mm), period: 5mm, thickness: 1mm, thickness_end: 2mm, grade_from: 0mm, grade_to: 20mm, quality: "draft")"#,
    ),
    (
        "edges.above",
        r#"field_to_solid(edges(box([10mm, 10mm, 10mm], align: "center"), r: 1mm), quality: "draft")"#,
        r#"field_to_solid(edges(box([10mm, 10mm, 10mm], align: "center"), above: 4mm, r: 1mm), quality: "draft")"#,
    ),
    (
        "edges.below",
        r#"field_to_solid(edges(box([10mm, 10mm, 10mm], align: "center"), r: 1mm), quality: "draft")"#,
        r#"field_to_solid(edges(box([10mm, 10mm, 10mm], align: "center"), below: -4mm, r: 1mm), quality: "draft")"#,
    ),
    (
        "edges.pos_axis",
        r#"field_to_solid(edges(box([10mm, 10mm, 10mm], align: "center"), above: 4mm, r: 1mm), quality: "draft")"#,
        r#"field_to_solid(edges(box([10mm, 10mm, 10mm], align: "center"), above: 4mm, pos_axis: "x", r: 1mm), quality: "draft")"#,
    ),
    (
        "edges.within_min",
        r#"field_to_solid(edges(box([10mm, 10mm, 10mm], align: "center"), r: 1mm), quality: "draft")"#,
        r#"field_to_solid(edges(box([10mm, 10mm, 10mm], align: "center"), within_min: [-6mm, -6mm, 4mm], r: 1mm), quality: "draft")"#,
    ),
    (
        "edges.within_max",
        r#"field_to_solid(edges(box([10mm, 10mm, 10mm], align: "center"), r: 1mm), quality: "draft")"#,
        r#"field_to_solid(edges(box([10mm, 10mm, 10mm], align: "center"), within_max: [6mm, 6mm, -4mm], r: 1mm), quality: "draft")"#,
    ),
    (
        "mirror.offset",
        r#"mirror(move(box(5mm, align: "center"), by: [10mm, 0mm, 0mm]), [1, 0, 0])"#,
        r#"mirror(move(box(5mm, align: "center"), by: [10mm, 0mm, 0mm]), [1, 0, 0], offset: 5mm)"#,
    ),
    (
        "symmetric.offset",
        r#"symmetric(move(box(5mm, align: "center"), by: [10mm, 0mm, 0mm]), axis: "x")"#,
        r#"symmetric(move(box(5mm, align: "center"), by: [10mm, 0mm, 0mm]), axis: "x", offset: 5mm)"#,
    ),
    (
        "split.axis",
        r#"split(box([10mm, 20mm, 30mm], align: "center"), 2mm)"#,
        r#"split(box([10mm, 20mm, 30mm], align: "center"), 2mm, axis: "x")"#,
    ),
    (
        "split.side",
        r#"split(box(10mm, align: "center"), 2mm)"#,
        r#"split(box(10mm, align: "center"), 2mm, side: "below")"#,
    ),
    (
        "section.axis",
        r#"extrude(section(box([10mm, 20mm, 30mm], align: "center"), 0mm), 1mm)"#,
        r#"extrude(section(box([10mm, 20mm, 30mm], align: "center"), 0mm, axis: "x"), 1mm)"#,
    ),
    (
        "blend.quality",
        r#"blend(box([10mm, 6mm, 4mm], align: "center"), move(box([10mm, 6mm, 4mm], align: "center"), by: [8mm, 0mm, 0mm]), r: 3mm)"#,
        r#"blend(box([10mm, 6mm, 4mm], align: "center"), move(box([10mm, 6mm, 4mm], align: "center"), by: [8mm, 0mm, 0mm]), r: 3mm, quality: "draft")"#,
    ),
    (
        "blend.cell",
        r#"blend(box([10mm, 6mm, 4mm], align: "center"), move(box([10mm, 6mm, 4mm], align: "center"), by: [8mm, 0mm, 0mm]), r: 3mm)"#,
        r#"blend(box([10mm, 6mm, 4mm], align: "center"), move(box([10mm, 6mm, 4mm], align: "center"), by: [8mm, 0mm, 0mm]), r: 3mm, cell: 1mm)"#,
    ),
    (
        "grow.quality",
        r#"grow(sphere(d: 10mm), by: 1mm)"#,
        r#"grow(sphere(d: 10mm), by: 1mm, quality: "draft")"#,
    ),
    (
        "grow.cell",
        r#"grow(sphere(d: 10mm), by: 1mm)"#,
        r#"grow(sphere(d: 10mm), by: 1mm, cell: 0.5mm)"#,
    ),
    (
        "shrink.quality",
        r#"shrink(sphere(d: 10mm), by: 1mm)"#,
        r#"shrink(sphere(d: 10mm), by: 1mm, quality: "draft")"#,
    ),
    (
        "shrink.cell",
        r#"shrink(sphere(d: 10mm), by: 1mm)"#,
        r#"shrink(sphere(d: 10mm), by: 1mm, cell: 0.5mm)"#,
    ),
    (
        "thicken.side",
        r#"thicken(sphere(d: 10mm), t: 1mm, quality: "draft")"#,
        r#"thicken(sphere(d: 10mm), t: 1mm, side: "inner", quality: "draft")"#,
    ),
    (
        "thicken.side_both",
        r#"thicken(sphere(d: 10mm), t: 1mm, quality: "draft")"#,
        r#"thicken(sphere(d: 10mm), t: 1mm, side: "both", quality: "draft")"#,
    ),
    (
        "thicken.quality",
        r#"thicken(sphere(d: 10mm), t: 1mm)"#,
        r#"thicken(sphere(d: 10mm), t: 1mm, quality: "draft")"#,
    ),
    (
        "thicken.cell",
        r#"thicken(sphere(d: 10mm), t: 1mm)"#,
        r#"thicken(sphere(d: 10mm), t: 1mm, cell: 0.5mm)"#,
    ),
    (
        "fillet.kind",
        r#"fillet(box([10mm, 10mm, 10mm]), r: 1mm, quality: "draft")"#,
        r#"fillet(box([10mm, 10mm, 10mm]), r: 1mm, kind: "concave", quality: "draft")"#,
    ),
    (
        "fillet.quality",
        r#"fillet(box([10mm, 10mm, 10mm]), r: 1mm)"#,
        r#"fillet(box([10mm, 10mm, 10mm]), r: 1mm, quality: "draft")"#,
    ),
    (
        "fillet.cell",
        r#"fillet(box([10mm, 10mm, 10mm]), r: 1mm)"#,
        r#"fillet(box([10mm, 10mm, 10mm]), r: 1mm, cell: 0.5mm)"#,
    ),
    (
        "lattice.kind",
        r#"lattice(box(10mm), period: 5mm, thickness: 1mm)"#,
        r#"lattice(box(10mm), period: 5mm, thickness: 1mm, kind: "schwarz-p")"#,
    ),
    (
        "lattice.quality",
        r#"lattice(box(10mm), period: 5mm, thickness: 1mm)"#,
        r#"lattice(box(10mm), period: 5mm, thickness: 1mm, quality: "draft")"#,
    ),
    (
        "lattice.cell",
        r#"lattice(box(10mm), period: 5mm, thickness: 1mm)"#,
        r#"lattice(box(10mm), period: 5mm, thickness: 1mm, cell: 0.5mm)"#,
    ),
    (
        "displace.quality",
        r#"displace(sphere(d: 10mm), amp: 0.5mm, scale: 3mm, seed: 1)"#,
        r#"displace(sphere(d: 10mm), amp: 0.5mm, scale: 3mm, seed: 1, quality: "draft")"#,
    ),
    (
        "displace.cell",
        r#"displace(sphere(d: 10mm), amp: 0.5mm, scale: 3mm, seed: 1)"#,
        r#"displace(sphere(d: 10mm), amp: 0.5mm, scale: 3mm, seed: 1, cell: 0.5mm)"#,
    ),
    (
        "hollow.method",
        r#"hollow(box([10mm, 10mm, 10mm]), wall: 2mm)"#,
        r#"hollow(box([10mm, 10mm, 10mm]), wall: 2mm, method: "offset")"#,
    ),
    (
        "hollow.quality",
        r#"hollow(box([10mm, 10mm, 10mm]), wall: 2mm, method: "offset")"#,
        r#"hollow(box([10mm, 10mm, 10mm]), wall: 2mm, method: "offset", quality: "draft")"#,
    ),
    (
        "hollow.cell",
        r#"hollow(box([10mm, 10mm, 10mm]), wall: 2mm, method: "offset")"#,
        r#"hollow(box([10mm, 10mm, 10mm]), wall: 2mm, method: "offset", cell: 0.5mm)"#,
    ),
    (
        "box.align",
        r#"box([10mm, 6mm, 4mm])"#,
        r#"box([10mm, 6mm, 4mm], align: "center")"#,
    ),
    (
        "cylinder.d2",
        r#"cylinder(h: 10mm, d: 6mm)"#,
        r#"cylinder(h: 10mm, d: 6mm, d2: 3mm)"#,
    ),
    (
        "cylinder.r2",
        r#"cylinder(h: 10mm, r: 3mm)"#,
        r#"cylinder(h: 10mm, r: 3mm, r2: 1mm)"#,
    ),
    (
        "cylinder.segments",
        r#"cylinder(h: 10mm, d: 6mm)"#,
        r#"cylinder(h: 10mm, d: 6mm, segments: 8)"#,
    ),
    (
        "cylinder.align",
        r#"cylinder(h: 10mm, d: 6mm)"#,
        r#"cylinder(h: 10mm, d: 6mm, align: "center")"#,
    ),
    (
        "sphere.segments",
        r#"sphere(d: 8mm)"#,
        r#"sphere(d: 8mm, segments: 8)"#,
    ),
    (
        "sphere.align",
        r#"sphere(d: 8mm)"#,
        r#"sphere(d: 8mm, align: "center")"#,
    ),
    (
        "torus.align",
        r#"torus(10mm, 2mm)"#,
        r#"torus(10mm, 2mm, align: "center")"#,
    ),
    (
        "capsule.segments",
        r#"capsule(h: 12mm, d: 4mm)"#,
        r#"capsule(h: 12mm, d: 4mm, segments: 8)"#,
    ),
    (
        "capsule.align",
        r#"capsule(h: 12mm, d: 4mm)"#,
        r#"capsule(h: 12mm, d: 4mm, align: "center")"#,
    ),
    (
        "rect.align",
        r#"extrude(rect([10mm, 6mm]), h: 2mm)"#,
        r#"extrude(rect([10mm, 6mm], align: "left"), h: 2mm)"#,
    ),
    (
        "rect.r",
        r#"extrude(rect([10mm, 6mm]), h: 2mm)"#,
        r#"extrude(rect([10mm, 6mm], r: 1mm), h: 2mm)"#,
    ),
    (
        "circle.segments",
        r#"extrude(circle(d: 6mm), h: 2mm)"#,
        r#"extrude(circle(d: 6mm, segments: 8), h: 2mm)"#,
    ),
    (
        "ellipse.segments",
        r#"extrude(ellipse([10mm, 6mm]), h: 2mm)"#,
        r#"extrude(ellipse([10mm, 6mm], segments: 8), h: 2mm)"#,
    ),
    (
        "ngon.circumscribed",
        r#"extrude(ngon(6, d: 10mm), h: 2mm)"#,
        r#"extrude(ngon(6, d: 10mm, circumscribed: true), h: 2mm)"#,
    ),
    (
        "polygon.holes",
        r#"extrude(polygon([[0mm, 0mm], [10mm, 0mm], [10mm, 10mm], [0mm, 10mm]]), h: 2mm)"#,
        r#"extrude(polygon([[0mm, 0mm], [10mm, 0mm], [10mm, 10mm], [0mm, 10mm]], holes: [[[3mm, 3mm], [6mm, 3mm], [6mm, 6mm]]]), h: 2mm)"#,
    ),
    (
        "slot2d.align",
        r#"extrude(slot2d(10mm, 4mm), h: 2mm)"#,
        r#"extrude(slot2d(10mm, 4mm, align: "left"), h: 2mm)"#,
    ),
    (
        "rotate_about.pivot",
        r#"rotate_about(box([10mm, 4mm, 4mm]), 45deg, [0, 0, 1])"#,
        r#"rotate_about(box([10mm, 4mm, 4mm]), 45deg, [0, 0, 1], pivot: [5mm, 0mm, 0mm])"#,
    ),
    (
        "symmetric.axis",
        r#"symmetric(box([4mm, 4mm, 4mm]).move([5mm, 5mm, 0mm]))"#,
        r#"symmetric(box([4mm, 4mm, 4mm]).move([5mm, 5mm, 0mm]), axis: "y")"#,
    ),
    (
        "offset.join",
        r#"extrude(offset(rect([10mm, 6mm]), 1mm), h: 2mm)"#,
        r#"extrude(offset(rect([10mm, 6mm]), 1mm, join: "round"), h: 2mm)"#,
    ),
    (
        "extrude.twist",
        r#"extrude(rect([10mm, 6mm]), h: 8mm)"#,
        r#"extrude(rect([10mm, 6mm]), h: 8mm, twist: 45deg)"#,
    ),
    (
        "extrude.scale",
        r#"extrude(rect([10mm, 6mm]), h: 8mm)"#,
        r#"extrude(rect([10mm, 6mm]), h: 8mm, scale: 0.5)"#,
    ),
    (
        "loft.at",
        r#"loft([rect([10mm, 10mm]), circle(d: 6mm), rect([4mm, 4mm])], h: 10mm)"#,
        r#"loft([rect([10mm, 10mm]), circle(d: 6mm), rect([4mm, 4mm])], at: [0mm, 2mm, 10mm])"#,
    ),
    (
        "loft.interp",
        r#"loft([rect([10mm, 10mm]), circle(d: 6mm), rect([4mm, 4mm])], h: 10mm)"#,
        r#"loft([rect([10mm, 10mm]), circle(d: 6mm), rect([4mm, 4mm])], h: 10mm, interp: "smooth")"#,
    ),
    (
        "loft.steps",
        r#"loft([rect([10mm, 10mm]), circle(d: 6mm), rect([4mm, 4mm])], h: 10mm, interp: "smooth")"#,
        r#"loft([rect([10mm, 10mm]), circle(d: 6mm), rect([4mm, 4mm])], h: 10mm, interp: "smooth", steps: 2)"#,
    ),
    (
        "loft.samples",
        r#"loft([rect([10mm, 10mm]), circle(d: 6mm, segments: 8)], h: 10mm)"#,
        r#"loft([rect([10mm, 10mm]), circle(d: 6mm, segments: 8)], h: 10mm, samples: 16)"#,
    ),
    (
        "revolve.angle",
        r#"revolve(polygon([[0mm, 0mm], [5mm, 0mm], [5mm, 5mm], [0mm, 5mm]]))"#,
        r#"revolve(polygon([[0mm, 0mm], [5mm, 0mm], [5mm, 5mm], [0mm, 5mm]]), angle: 180deg)"#,
    ),
    (
        "revolve.segments",
        r#"revolve(polygon([[0mm, 0mm], [5mm, 0mm], [5mm, 5mm], [0mm, 5mm]]))"#,
        r#"revolve(polygon([[0mm, 0mm], [5mm, 0mm], [5mm, 5mm], [0mm, 5mm]]), segments: 8)"#,
    ),
    (
        "trim.offset",
        r#"trim(box([4mm, 4mm, 4mm]), normal: [0, 0, 1], offset: 2mm)"#,
        r#"trim(box([4mm, 4mm, 4mm]), normal: [0, 0, 1], offset: 3mm)"#,
    ),
    (
        "trim.keep",
        r#"trim(box([4mm, 4mm, 4mm]), normal: [0, 0, 1], offset: 2mm)"#,
        r#"trim(box([4mm, 4mm, 4mm]), normal: [0, 0, 1], offset: 2mm, keep: "above")"#,
    ),
    (
        "hole.fit",
        r#"box([10mm, 10mm, 10mm]) - hole(d: 3mm, depth: 5mm)"#,
        r#"box([10mm, 10mm, 10mm]) - hole(d: 3mm, depth: 5mm, fit: "loose")"#,
    ),
    (
        "hole.comp",
        r#"box([10mm, 10mm, 10mm]) - hole(d: 3mm, depth: 5mm)"#,
        r#"box([10mm, 10mm, 10mm]) - hole(d: 3mm, depth: 5mm, comp: false)"#,
    ),
    (
        "slot.fit",
        r#"box([10mm, 10mm, 10mm]) - slot(w: 2mm, l: 4mm, depth: 3mm)"#,
        r#"box([10mm, 10mm, 10mm]) - slot(w: 2mm, l: 4mm, depth: 3mm, fit: "loose")"#,
    ),
    (
        "slot.comp",
        r#"box([10mm, 10mm, 10mm]) - slot(w: 2mm, l: 4mm, depth: 3mm)"#,
        r#"box([10mm, 10mm, 10mm]) - slot(w: 2mm, l: 4mm, depth: 3mm, comp: false)"#,
    ),
    (
        "counterbore.fit",
        r#"box([10mm, 10mm, 10mm]) - counterbore(d: 3mm, depth: 6mm, head_d: 6mm, head_depth: 2mm)"#,
        r#"box([10mm, 10mm, 10mm]) - counterbore(d: 3mm, depth: 6mm, head_d: 6mm, head_depth: 2mm, fit: "loose")"#,
    ),
    (
        "counterbore.comp",
        r#"box([10mm, 10mm, 10mm]) - counterbore(d: 3mm, depth: 6mm, head_d: 6mm, head_depth: 2mm)"#,
        r#"box([10mm, 10mm, 10mm]) - counterbore(d: 3mm, depth: 6mm, head_d: 6mm, head_depth: 2mm, comp: false)"#,
    ),
    (
        "countersink.angle",
        r#"box([10mm, 10mm, 10mm]) - countersink(d: 3mm, depth: 6mm, head_d: 6mm)"#,
        r#"box([10mm, 10mm, 10mm]) - countersink(d: 3mm, depth: 6mm, head_d: 6mm, angle: 60deg)"#,
    ),
    (
        "countersink.fit",
        r#"box([10mm, 10mm, 10mm]) - countersink(d: 3mm, depth: 6mm, head_d: 6mm)"#,
        r#"box([10mm, 10mm, 10mm]) - countersink(d: 3mm, depth: 6mm, head_d: 6mm, fit: "loose")"#,
    ),
    (
        "drill.depth",
        r#"drill(box([10mm, 10mm, 10mm]), at: anchor(box([10mm, 10mm, 10mm]), "top"), d: 3mm)"#,
        r#"drill(box([10mm, 10mm, 10mm]), at: anchor(box([10mm, 10mm, 10mm]), "top"), d: 3mm, depth: 4mm)"#,
    ),
    (
        "drill.fit",
        r#"drill(box([10mm, 10mm, 10mm]), at: anchor(box([10mm, 10mm, 10mm]), "top"), d: 3mm, depth: 4mm)"#,
        r#"drill(box([10mm, 10mm, 10mm]), at: anchor(box([10mm, 10mm, 10mm]), "top"), d: 3mm, depth: 4mm, fit: "loose")"#,
    ),
    (
        "standoff.hole_d",
        r#"standoff(h: 6mm, d: 6mm)"#,
        r#"standoff(h: 6mm, d: 6mm, hole_d: 3mm)"#,
    ),
    (
        "standoff.hole_depth",
        r#"standoff(h: 6mm, d: 6mm, hole_d: 3mm)"#,
        r#"standoff(h: 6mm, d: 6mm, hole_d: 3mm, hole_depth: 2mm)"#,
    ),
    (
        "standoff.fit",
        r#"standoff(h: 6mm, d: 6mm, hole_d: 3mm)"#,
        r#"standoff(h: 6mm, d: 6mm, hole_d: 3mm, fit: "loose")"#,
    ),
    (
        "rib.taper",
        r#"rib(length: 10mm, height: 5mm, thickness: 2mm)"#,
        r#"rib(length: 10mm, height: 5mm, thickness: 2mm, taper: 1mm)"#,
    ),
    (
        "rounded_box.align",
        r#"rounded_box([10mm, 10mm, 10mm], r: 2mm)"#,
        r#"rounded_box([10mm, 10mm, 10mm], r: 2mm, align: "center")"#,
    ),
    (
        "rounded_box.segments",
        r#"rounded_box([10mm, 10mm, 10mm], r: 2mm)"#,
        r#"rounded_box([10mm, 10mm, 10mm], r: 2mm, segments: 8)"#,
    ),
    (
        "chamfer_box.align",
        r#"chamfer_box([10mm, 10mm, 10mm], c: 1mm)"#,
        r#"chamfer_box([10mm, 10mm, 10mm], c: 1mm, align: "center")"#,
    ),
    (
        "hollow.open",
        r#"hollow(box([10mm, 10mm, 10mm]), wall: 2mm)"#,
        r#"hollow(box([10mm, 10mm, 10mm]), wall: 2mm, open: "top")"#,
    ),
    (
        "grid_pattern.align",
        r#"grid_pattern(box([2mm, 2mm, 2mm]), nx: 2, ny: 2, dx: 5mm, dy: 5mm)"#,
        r#"grid_pattern(box([2mm, 2mm, 2mm]), nx: 2, ny: 2, dx: 5mm, dy: 5mm, align: "center")"#,
    ),
    (
        "polar_pattern.angle",
        r#"polar_pattern(box([2mm, 2mm, 2mm]).move([5mm, 0mm, 0mm]), 4)"#,
        r#"polar_pattern(box([2mm, 2mm, 2mm]).move([5mm, 0mm, 0mm]), 4, angle: 180deg)"#,
    ),
    (
        "polar_pattern.axis",
        r#"polar_pattern(box([2mm, 2mm, 2mm]).move([5mm, 0mm, 0mm]), 4)"#,
        r#"polar_pattern(box([2mm, 2mm, 2mm]).move([5mm, 0mm, 0mm]), 4, axis: [0, 1, 0])"#,
    ),
    (
        "screw_hole.clearance",
        r#"box([10mm, 10mm, 10mm]) - screw_hole("M3", depth: 5mm)"#,
        r#"box([10mm, 10mm, 10mm]) - screw_hole("M3", depth: 5mm, clearance: "loose")"#,
    ),
    (
        "screw_hole.head",
        r#"box([10mm, 10mm, 10mm]) - screw_hole("M3", depth: 5mm)"#,
        r#"box([10mm, 10mm, 10mm]) - screw_hole("M3", depth: 5mm, head: "counterbore")"#,
    ),
    (
        "nut_trap.depth",
        r#"box([10mm, 10mm, 10mm], align: "top") - nut_trap("M3")"#,
        r#"box([10mm, 10mm, 10mm], align: "top") - nut_trap("M3", depth: 2mm)"#,
    ),
    (
        "nut_trap.fit",
        r#"box([10mm, 10mm, 10mm], align: "top") - nut_trap("M3")"#,
        r#"box([10mm, 10mm, 10mm], align: "top") - nut_trap("M3", fit: "loose")"#,
    ),
    (
        "nut_trap.comp",
        r#"box([10mm, 10mm, 10mm], align: "top") - nut_trap("M3")"#,
        r#"box([10mm, 10mm, 10mm], align: "top") - nut_trap("M3", comp: false)"#,
    ),
    (
        "heat_insert_hole.depth",
        r#"box([10mm, 10mm, 10mm], align: "top") - heat_insert_hole("M3")"#,
        r#"box([10mm, 10mm, 10mm], align: "top") - heat_insert_hole("M3", depth: 2mm)"#,
    ),
    (
        "heat_insert_hole.fit",
        r#"box([10mm, 10mm, 10mm], align: "top") - heat_insert_hole("M3")"#,
        r#"box([10mm, 10mm, 10mm], align: "top") - heat_insert_hole("M3", fit: "loose")"#,
    ),
    (
        "heat_insert_hole.comp",
        r#"box([10mm, 10mm, 10mm], align: "top") - heat_insert_hole("M3")"#,
        r#"box([10mm, 10mm, 10mm], align: "top") - heat_insert_hole("M3", comp: false)"#,
    ),
    (
        "box_with_lid.wall",
        r#"box_with_lid(inner: [40mm, 30mm, 20mm]).base"#,
        r#"box_with_lid(inner: [40mm, 30mm, 20mm], wall: 3mm).base"#,
    ),
    (
        "box_with_lid.lid_t",
        r#"box_with_lid(inner: [40mm, 30mm, 20mm]).lid"#,
        r#"box_with_lid(inner: [40mm, 30mm, 20mm], lid_t: 3mm).lid"#,
    ),
    (
        "box_with_lid.lip_h",
        r#"box_with_lid(inner: [40mm, 30mm, 20mm]).lid"#,
        r#"box_with_lid(inner: [40mm, 30mm, 20mm], lip_h: 4mm).lid"#,
    ),
    (
        "box_with_lid.screw",
        r#"box_with_lid(inner: [40mm, 30mm, 20mm]).base"#,
        r#"box_with_lid(inner: [40mm, 30mm, 20mm], screw: "M4").base"#,
    ),
    (
        "box_with_lid.insert",
        r#"box_with_lid(inner: [40mm, 30mm, 20mm]).base"#,
        r#"box_with_lid(inner: [40mm, 30mm, 20mm], insert: true).base"#,
    ),
    (
        "material.name",
        r##"material(box(10mm), color: hex("#00FF00"))"##,
        r##"material(box(10mm), color: hex("#00FF00"), name: "lid")"##,
    ),
    (
        "edges.r",
        r#"field_to_solid(edges(box([10mm, 10mm, 10mm]), r: 1mm), quality: "draft")"#,
        r#"field_to_solid(edges(box([10mm, 10mm, 10mm]), r: 2mm), quality: "draft")"#,
    ),
    (
        "edges.dir",
        r#"field_to_solid(edges(box([10mm, 10mm, 10mm]), r: 1mm), quality: "draft")"#,
        r#"field_to_solid(edges(box([10mm, 10mm, 10mm]), dir: "z", r: 1mm), quality: "draft")"#,
    ),
    (
        "edges.kind",
        r#"field_to_solid(edges(box([20mm, 10mm, 5mm]) + box([10mm, 10mm, 10mm]), r: 1mm), quality: "draft")"#,
        r#"field_to_solid(edges(box([20mm, 10mm, 5mm]) + box([10mm, 10mm, 10mm]), kind: "convex", r: 1mm), quality: "draft")"#,
    ),
    (
        "edges.angle",
        r#"field_to_solid(edges(chamfer_box([10mm, 10mm, 10mm], c: 2mm), angle: 10deg, r: 1mm), quality: "draft")"#,
        r#"field_to_solid(edges(chamfer_box([10mm, 10mm, 10mm], c: 2mm), angle: 40deg, r: 1mm), quality: "draft")"#,
    ),
    (
        "chamfer.edges",
        r#"chamfer(box([10mm, 10mm, 10mm]), c: 1mm, quality: "draft")"#,
        r#"chamfer(box([10mm, 10mm, 10mm]), c: 1mm, edges: edges(box([10mm, 10mm, 10mm]), dir: "z"), quality: "draft")"#,
    ),
    (
        "chamfer.quality",
        r#"chamfer(box([10mm, 10mm, 10mm]), c: 1mm)"#,
        r#"chamfer(box([10mm, 10mm, 10mm]), c: 1mm, quality: "draft")"#,
    ),
    (
        "chamfer.cell",
        r#"chamfer(box([10mm, 10mm, 10mm]), c: 1mm)"#,
        r#"chamfer(box([10mm, 10mm, 10mm]), c: 1mm, cell: 0.5mm)"#,
    ),
    (
        "fillet.edges",
        r#"fillet(box([10mm, 10mm, 10mm]), r: 1mm, quality: "draft")"#,
        r#"fillet(box([10mm, 10mm, 10mm]), r: 1mm, edges: edges(box([10mm, 10mm, 10mm]), dir: "z"), quality: "draft")"#,
    ),
    (
        "faces.dir",
        r#"field_to_solid(faces(box([10mm, 10mm, 10mm]), r: 1mm), quality: "draft")"#,
        r#"field_to_solid(faces(box([10mm, 10mm, 10mm]), dir: "x", r: 1mm), quality: "draft")"#,
    ),
    (
        "faces.angle",
        r#"field_to_solid(faces(chamfer_box([10mm, 10mm, 10mm], c: 2mm), angle: 10deg, r: 1mm), quality: "draft")"#,
        r#"field_to_solid(faces(chamfer_box([10mm, 10mm, 10mm], c: 2mm), angle: 60deg, r: 1mm), quality: "draft")"#,
    ),
    (
        "faces.r",
        r#"field_to_solid(faces(box([10mm, 10mm, 10mm]), r: 1mm), quality: "draft")"#,
        r#"field_to_solid(faces(box([10mm, 10mm, 10mm]), r: 2mm), quality: "draft")"#,
    ),
    (
        "fillet.faces",
        r#"fillet(box([10mm, 10mm, 10mm]), r: 2mm, quality: "draft")"#,
        r#"fillet(box([10mm, 10mm, 10mm]), r: 2mm, faces: faces(box([10mm, 10mm, 10mm]), dir: "z"), quality: "draft")"#,
    ),
    (
        "chamfer.faces",
        r#"chamfer(box([10mm, 10mm, 10mm]), c: 1mm, quality: "draft")"#,
        r#"chamfer(box([10mm, 10mm, 10mm]), c: 1mm, faces: faces(box([10mm, 10mm, 10mm]), dir: "z"), quality: "draft")"#,
    ),
    (
        "refine.max_edge",
        r#"refine(box(10mm), max_edge: 5mm)"#,
        r#"refine(box(10mm), max_edge: 2mm)"#,
    ),
];

/// Casi noti in cui il parametro non cambia il risultato. Ogni voce va motivata.
const EXCEPTIONS: &[(&str, &str)] = &[
    (
        "refine.max_edge",
        "refine e' un'identita' geometrica: cambia la tassellazione ma non volume, bbox ne' baricentro, che sono quelli confrontati dalla firma",
    ),
    (
        "material.name",
        "il nome non entra nell'IR ne' nella geometria; nessun effetto finche' M-41c non lo esporta (OBJ+MTL/3MF); poi rimuovere l'eccezione",
    ),
];

/// Firma geometrica (volume, bbox, baricentro) calcolata dentro Sloth, prima dell'orientamento.
const SIG: &str = r#"fn sig(s: Solid) -> Str {
    str(volume(s)) + "|" + str(bbox(s).min.x) + "|" + str(bbox(s).min.y) + "|" + str(bbox(s).min.z)
        + "|" + str(bbox(s).max.x) + "|" + str(bbox(s).max.y) + "|" + str(bbox(s).max.z)
        + "|" + str(center_of_mass(s).x) + "|" + str(center_of_mass(s).y) + "|" + str(center_of_mass(s).z)
}"#;

/// `Ok(true)` se base e variante hanno la stessa firma; `Err` se una non compila.
fn same_result(base: &str, with: &str) -> Result<bool, String> {
    let src = format!(
        "sloth 1.2;\nuse std::fasteners::*;\nuse std::enclosure::*;\nprocess {{ printer: \"bambu-a1\", material: \"pla\", hole_comp: 0.2mm }};\n{SIG}\npart P() {{\n    let a = {base};\n    let b = {with};\n    assert sig(a) != sig(b), \"same\";\n    a\n}}\n"
    );
    let out = build_source("param_effects.sloth", &src, &BuildOptions::default());
    let errs: Vec<(String, String)> = out
        .diagnostic_report
        .diagnostics
        .iter()
        .filter(|d| d.code.starts_with("FRM-E"))
        .map(|d| (d.code.clone(), d.message.clone()))
        .collect();
    if errs.is_empty() {
        return Ok(false);
    }
    if errs.iter().all(|(c, _)| c == "FRM-E5201") {
        return Ok(true);
    }
    Err(errs
        .iter()
        .map(|(c, m)| format!("{c}: {m}"))
        .collect::<Vec<_>>()
        .join(" | "))
}

#[test]
fn every_optional_param_changes_the_result() {
    let mut problems = Vec::new();
    for (label, base, with) in CASES {
        if EXCEPTIONS.iter().any(|(l, _)| l == label) {
            continue;
        }
        match same_result(base, with) {
            Ok(true) => problems.push(format!("{label}: IGNORATO (stessa firma)")),
            Ok(false) => {}
            Err(e) => problems.push(format!("{label}: non compila: {e}")),
        }
    }
    assert!(problems.is_empty(), "\n{}\n", problems.join("\n"));
}
