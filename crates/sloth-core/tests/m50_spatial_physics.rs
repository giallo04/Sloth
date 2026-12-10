// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-50: Interrogazione spaziale (`bbox(Field)`, `closest_point`, `distance_between`,
//! `intersects`, `ray_cast`, `section_area`, `min_wall`), proiezione geodetica (`project_path`)
//! e analisi fisica (`inertia_tensor`, `balance_check`).

use sloth_core::{BuildOptions, build_source};

fn build(body: &str) -> sloth_core::BuildOutput {
    let s = format!("sloth 1.2;\npart P() {{\n    {body}\n}}\n");
    build_source("a.sloth", &s, &BuildOptions::default())
}

#[test]
fn m50_spatial_queries_on_solid_and_field() {
    let out = build(
        r#"
        let b = box([10mm, 10mm, 10mm]);
        let f = field_sphere(r: 5mm);
        let fb = bbox(f);
        assert fb.size.x == 10mm, "field bbox size";

        let cp = closest_point(b, [8mm, 0mm, 5mm]);
        assert cp.distance > 2.9mm && cp.distance < 3.1mm, "cp distance";
        assert cp.signed_distance > 2.9mm, "cp signed distance out";

        let cp_in = closest_point(b, [0mm, 0mm, 5mm]);
        assert cp_in.signed_distance < 0mm, "cp signed distance in";

        let b2 = move(box([4mm, 4mm, 4mm]), by: [12mm, 0mm, 0mm]);
        assert !(intersects(b, b2)), "disjoint boxes";
        let d = distance_between(b, b2);
        assert d > 4.9mm && d < 5.1mm, "distance between disjoint";

        let b3 = move(box([4mm, 4mm, 4mm]), by: [4mm, 0mm, 2mm]);
        assert intersects(b, b3), "overlapping boxes";

        let hit = ray_cast(b, [-20mm, 0mm, 5mm], [1, 0, 0]);
        assert hit.hit, "ray hit";
        assert hit.distance > 14.9mm && hit.distance < 15.1mm, "ray distance";

        let miss = ray_cast(b, [-20mm, 50mm, 5mm], [1, 0, 0]);
        assert !(miss.hit), "ray miss";

        let sa = section_area(b, 5mm);
        assert sa > 99mm2 && sa < 101mm2, "section area";

        let mw = min_wall(b);
        assert mw > 9.9mm && mw < 10.1mm, "min wall";

        b
        "#,
    );
    assert_eq!(out.exit_code, 0, "{:?}", out.diagnostic_report);
}

#[test]
fn m50_project_path_onto_curved_solid_and_field() {
    let out = build(
        r#"
        let dome_field = clip(
            field_sphere(r: 12mm),
            normal: [0, 0, -1],
            offset: 0mm,
            keep: "below"
        );
        let dome = field_to_solid(dome_field, cell: 0.8mm);
        let p2 = path([[-4mm, 0mm], [0mm, 0mm], [4mm, 0mm]]);
        let fr = frame(origin: [0mm, 0mm, 15mm], z: [0, 0, 1], x: [1, 0, 0]);
        let p3 = project_path(dome, p2, fr);
        let mid = point_at(p3, 0.5);
        assert mid.z > 11.2mm && mid.z < 12.2mm, "projected point z on dome";
        assert path_length(p3) > 8.0mm, "projected path length";
        dome
        "#,
    );
    assert_eq!(out.exit_code, 0, "{:?}", out.diagnostic_report);
}

#[test]
fn m50_inertia_tensor_and_balance_check() {
    let out = build(
        r#"
        let stable = box([20mm, 20mm, 10mm]);
        let inr = inertia_tensor(stable, density: 1.0);
        assert inr.volume > 3999mm3 && inr.volume < 4001mm3, "inertia volume";
        assert inr.mass > 3999.0 && inr.mass < 4001.0, "inertia mass";
        assert inr.Ixx > 0.0 && inr.Izz > inr.Ixx, "inertia moments";

        let bal_ok = balance_check(stable);
        assert bal_ok.balanced, "stable box balanced";
        assert bal_ok.margin > 9.9mm, "stable margin";
        assert bal_ok.support_area > 399mm2, "stable support area";

        let leaning = union([
            box([6mm, 6mm, 2mm]),
            move(box([6mm, 6mm, 20mm]), by: [15mm, 0mm, 2mm])
        ]);
        let bal_bad = balance_check(leaning);
        assert !(bal_bad.balanced), "leaning solid unbalanced";
        assert bal_bad.margin < 0mm, "leaning margin negative";

        stable
        "#,
    );
    assert_eq!(out.exit_code, 0, "{:?}", out.diagnostic_report);
}
