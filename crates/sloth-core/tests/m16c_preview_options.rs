// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! M-16c: opzioni di anteprima (`BuildOptions::preview`): viste, sezione, zoom, cella,
//! turntable e anteprima di un piatto.

use sloth_core::{BuildOptions, BuildOutput, build_source};
use sloth_export::preview::{Cutaway, PreviewRequest, View};

const BODY: &str = "hollow(box([20mm, 20mm, 20mm]), wall: 2mm)";

fn build_with(src: &str, req: Option<PreviewRequest>) -> BuildOutput {
    let mut opts = BuildOptions::default();
    opts.dfam.set_lenient(true);
    opts.allow_open_mesh = true;
    opts.export_png = true;
    opts.preview = req;
    build_source("m16c.sloth", src, &opts)
}

fn part(body: &str, req: Option<PreviewRequest>) -> BuildOutput {
    build_with(&format!("sloth 1.2;\npart P() {{\n{body}\n}}\n"), req)
}

fn pngs(o: &BuildOutput) -> Vec<&sloth_core::BuiltFile> {
    o.extra_files
        .iter()
        .filter(|f| f.file_name.ends_with(".png"))
        .collect()
}

/// Larghezza e altezza dal chunk IHDR.
fn dims(png: &[u8]) -> (u32, u32) {
    let w = u32::from_be_bytes([png[16], png[17], png[18], png[19]]);
    let h = u32::from_be_bytes([png[20], png[21], png[22], png[23]]);
    (w, h)
}

fn req() -> PreviewRequest {
    PreviewRequest {
        cell: 64,
        ..PreviewRequest::default()
    }
}

#[test]
fn m16c_default_preview_is_a_2x2_grid() {
    let o = part(BODY, Some(req()));
    assert!(o.exit_code == 0, "{:?}", o.diagnostic_report.diagnostics);
    let p = pngs(&o);
    assert_eq!(p.len(), 1);
    assert_eq!(dims(&p[0].bytes), (128, 128));
}

#[test]
fn m16c_cell_size_changes_the_image_size() {
    let mut r = req();
    r.cell = 96;
    let o = part(BODY, Some(r));
    assert_eq!(dims(&pngs(&o)[0].bytes), (192, 192));
}

#[test]
fn m16c_single_view_is_one_cell() {
    let mut r = req();
    r.options.views = vec![View::Bottom];
    let o = part(BODY, Some(r));
    assert_eq!(dims(&pngs(&o)[0].bytes), (64, 64));
}

#[test]
fn m16c_six_views_make_a_3x2_grid() {
    let mut r = req();
    r.options.views = vec![
        View::Iso,
        View::Front,
        View::Back,
        View::Left,
        View::Right,
        View::Bottom,
    ];
    let o = part(BODY, Some(r));
    assert_eq!(dims(&pngs(&o)[0].bytes), (192, 128));
}

#[test]
fn m16c_cutaway_and_zoom_change_the_image() {
    let mut base = req();
    base.options.views = vec![View::Front];
    let plain = part(BODY, Some(base.clone()));
    let mut cut = base.clone();
    cut.options.cutaway = Some(Cutaway {
        axis: 0,
        offset: 0.0,
    });
    let cutaway = part(BODY, Some(cut));
    assert_ne!(pngs(&plain)[0].bytes, pngs(&cutaway)[0].bytes);
    let mut z = base.clone();
    z.options.zoom = 2.0;
    let zoomed = part(BODY, Some(z));
    assert_ne!(pngs(&plain)[0].bytes, pngs(&zoomed)[0].bytes);
}

#[test]
fn m16c_turntable_writes_one_numbered_png_per_frame() {
    let mut r = req();
    r.turntable = 4;
    let o = part("hollow(box([20mm, 10mm, 10mm]), wall: 2mm)", Some(r));
    let names: Vec<&str> = pngs(&o).iter().map(|f| f.file_name.as_str()).collect();
    assert_eq!(names, ["P_000.png", "P_001.png", "P_002.png", "P_003.png"]);
    assert_ne!(pngs(&o)[0].bytes, pngs(&o)[1].bytes);
}

#[test]
fn m16c_preview_is_deterministic() {
    let mut r = req();
    r.turntable = 3;
    r.options.cutaway = Some(Cutaway {
        axis: 2,
        offset: 12.0,
    });
    let a = part(BODY, Some(r.clone()));
    let b = part(BODY, Some(r));
    assert_eq!(pngs(&a).len(), pngs(&b).len());
    for (x, y) in pngs(&a).iter().zip(pngs(&b)) {
        assert_eq!(x.bytes, y.bytes);
    }
}

#[test]
fn m16c_none_preview_equals_the_default_request() {
    let a = part(BODY, None);
    let r = PreviewRequest {
        cell: 400,
        ..PreviewRequest::default()
    };
    let b = part(BODY, Some(r));
    assert_eq!(pngs(&a)[0].bytes, pngs(&b)[0].bytes);
}

#[test]
fn m16c_plate_gets_a_png_preview_with_colors() {
    let src = r#"sloth 1.2;
part A() { paint(box([10mm, 10mm, 10mm]), color: rgb(255, 0, 0)) }
part B() { paint(box([8mm, 8mm, 8mm]), color: rgb(0, 0, 255)) }
plate Print {
    place A();
    place B(), copies: 2;
}
"#;
    let o = build_with(src, Some(req()));
    assert!(o.exit_code == 0, "{:?}", o.diagnostic_report.diagnostics);
    let p: Vec<&str> = pngs(&o).iter().map(|f| f.file_name.as_str()).collect();
    assert!(p.contains(&"Print.png"), "{p:?}");
    let plate = pngs(&o)
        .into_iter()
        .find(|f| f.file_name == "Print.png")
        .unwrap();
    assert_eq!(&plate.bytes[1..4], b"PNG");
}
