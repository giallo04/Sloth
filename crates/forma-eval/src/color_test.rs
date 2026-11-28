//! M-40b1: `rgb`, `hex`, `paint`, `material`.

use crate::stdlib::{EvalArg, EvalContext, ProcessParams, call_builtin};
use crate::value::Value;
use forma_ir::IrArena;
use forma_kernel::FallbackMeshKernel;

fn run(arena: &mut IrArena, name: &str, args: Vec<EvalArg>) -> Result<Value, String> {
    let mut kernel = FallbackMeshKernel::new();
    let proc = ProcessParams::default();
    let mut tolerances = Vec::new();
    let mut ctx = EvalContext {
        arena,
        kernel: &mut kernel,
        process: &proc,
        tolerances: &mut tolerances,
        base_dir: None,
        max_triangles: 1_000_000,
        max_cells: 8_000_000,
    };
    call_builtin(name, &args, &mut ctx)
}

fn pos(v: Value) -> EvalArg {
    EvalArg {
        name: None,
        value: v,
    }
}

fn named(n: &str, v: Value) -> EvalArg {
    EvalArg {
        name: Some(n.to_string()),
        value: v,
    }
}

fn unit_box(arena: &mut IrArena) -> Value {
    let size = Value::Vec3([10.0, 10.0, 10.0], forma_units::Dim::LENGTH);
    run(arena, "box", vec![pos(size)]).unwrap()
}

fn color_of(v: &Value) -> u32 {
    match v {
        Value::Color(c) => *c,
        other => panic!("not a color: {other}"),
    }
}

fn node_of(v: &Value) -> forma_ir::NodeId {
    match v {
        Value::Solid(s) => s.node,
        other => panic!("not a solid: {other}"),
    }
}

#[test]
fn m40b_rgb_packs_channels_and_defaults_alpha() {
    let mut a = IrArena::new();
    let c = run(
        &mut a,
        "rgb",
        vec![
            pos(Value::Int(255)),
            pos(Value::Int(0)),
            pos(Value::Int(16)),
        ],
    )
    .unwrap();
    assert_eq!(color_of(&c), 0xFF00_10FF);
    let c = run(
        &mut a,
        "rgb",
        vec![
            pos(Value::Int(1)),
            pos(Value::Int(2)),
            pos(Value::Int(3)),
            named("a", Value::Int(128)),
        ],
    )
    .unwrap();
    assert_eq!(color_of(&c), 0x0102_0380);
}

#[test]
fn m40b_rgb_out_of_range_is_e5340() {
    let mut a = IrArena::new();
    let e = run(
        &mut a,
        "rgb",
        vec![pos(Value::Int(300)), pos(Value::Int(0)), pos(Value::Int(0))],
    )
    .unwrap_err();
    assert!(e.starts_with("E5340"), "{e}");
    let e = run(
        &mut a,
        "rgb",
        vec![pos(Value::Int(-1)), pos(Value::Int(0)), pos(Value::Int(0))],
    )
    .unwrap_err();
    assert!(e.starts_with("E5340"), "{e}");
}

#[test]
fn m40b_hex_accepts_six_and_eight_digits() {
    let mut a = IrArena::new();
    let c = run(&mut a, "hex", vec![pos(Value::Str("#2288CC".into()))]).unwrap();
    assert_eq!(color_of(&c), 0x2288_CCFF);
    let c = run(&mut a, "hex", vec![pos(Value::Str("#2288cc80".into()))]).unwrap();
    assert_eq!(color_of(&c), 0x2288_CC80);
}

#[test]
fn m40b_hex_invalid_is_e5341() {
    let mut a = IrArena::new();
    for bad in ["red", "2288CC", "#12345", "#GGGGGG", "#2288CC8", ""] {
        let e = run(&mut a, "hex", vec![pos(Value::Str(bad.into()))]).unwrap_err();
        assert!(e.starts_with("E5341"), "{bad}: {e}");
    }
}

#[test]
fn m40b_paint_last_color_wins() {
    let mut a = IrArena::new();
    let b = unit_box(&mut a);
    let red = run(
        &mut a,
        "rgb",
        vec![pos(Value::Int(255)), pos(Value::Int(0)), pos(Value::Int(0))],
    )
    .unwrap();
    let blue = run(
        &mut a,
        "rgb",
        vec![pos(Value::Int(0)), pos(Value::Int(0)), pos(Value::Int(255))],
    )
    .unwrap();
    let p1 = run(&mut a, "paint", vec![pos(b.clone()), pos(red)]).unwrap();
    let p2 = run(&mut a, "paint", vec![pos(p1), pos(blue.clone())]).unwrap();
    let direct = run(&mut a, "paint", vec![pos(b), pos(blue)]).unwrap();
    assert!(node_of(&p2) == node_of(&direct));
}

#[test]
fn m40b_material_is_paint_and_ignores_name() {
    let mut a = IrArena::new();
    let b = unit_box(&mut a);
    let c = run(&mut a, "hex", vec![pos(Value::Str("#00FF00".into()))]).unwrap();
    let m = run(
        &mut a,
        "material",
        vec![
            pos(b.clone()),
            pos(c.clone()),
            named("name", Value::Str("lid".into())),
        ],
    )
    .unwrap();
    let p = run(&mut a, "paint", vec![pos(b), pos(c)]).unwrap();
    assert!(node_of(&m) == node_of(&p));
}

#[test]
fn m40b_paint_rejects_non_color_and_transparent() {
    let mut a = IrArena::new();
    let b = unit_box(&mut a);
    let e = run(&mut a, "paint", vec![pos(b.clone()), pos(Value::Int(3))]).unwrap_err();
    assert!(e.starts_with("E4010"), "{e}");
    let clear = run(
        &mut a,
        "rgb",
        vec![
            pos(Value::Int(1)),
            pos(Value::Int(2)),
            pos(Value::Int(3)),
            named("a", Value::Int(0)),
        ],
    )
    .unwrap();
    let e = run(&mut a, "paint", vec![pos(b), pos(clear)]).unwrap_err();
    assert!(e.starts_with("E5340"), "{e}");
}

#[test]
fn m40b_color_display() {
    assert_eq!(Value::Color(0x2288_CCFF).to_string(), "#2288CC");
    assert_eq!(Value::Color(0x2288_CC80).to_string(), "#2288CC80");
}

#[test]
fn m40b2_mix_endpoints_and_midpoint() {
    let mut a = IrArena::new();
    let black = Value::Color(0x0000_00FF);
    let white = Value::Color(0xFFFF_FFFF);
    let m = |a: &mut IrArena, t: Value| {
        run(
            a,
            "mix",
            vec![pos(black.clone()), pos(white.clone()), pos(t)],
        )
        .unwrap()
    };
    assert_eq!(color_of(&m(&mut a, Value::Int(0))), 0x0000_00FF);
    assert_eq!(color_of(&m(&mut a, Value::Int(1))), 0xFFFF_FFFF);
    assert_eq!(color_of(&m(&mut a, Value::Num(0.5))), 0x8080_80FF);
}

#[test]
fn m40b2_mix_is_deterministic_and_mixes_alpha() {
    let mut a = IrArena::new();
    let c1 = Value::Color(0xFF00_0000);
    let c2 = Value::Color(0x0000_FFFF);
    let r1 = run(
        &mut a,
        "mix",
        vec![pos(c1.clone()), pos(c2.clone()), pos(Value::Num(0.25))],
    )
    .unwrap();
    let r2 = run(&mut a, "mix", vec![pos(c1), pos(c2), pos(Value::Num(0.25))]).unwrap();
    assert_eq!(color_of(&r1), color_of(&r2));
    assert_eq!(color_of(&r1), 0xBF00_40BF);
}

#[test]
fn m40b2_mix_t_out_of_range_is_e5342() {
    let mut a = IrArena::new();
    let c = Value::Color(0x1122_33FF);
    for t in [Value::Num(1.5), Value::Num(-0.1), Value::Num(f64::NAN)] {
        let e = run(&mut a, "mix", vec![pos(c.clone()), pos(c.clone()), pos(t)]).unwrap_err();
        assert!(e.starts_with("E5342"), "{e}");
    }
}

#[test]
fn m40b2_mix_rejects_non_color() {
    let mut a = IrArena::new();
    let c = Value::Color(0x1122_33FF);
    let e = run(
        &mut a,
        "mix",
        vec![pos(Value::Int(1)), pos(c), pos(Value::Num(0.5))],
    )
    .unwrap_err();
    assert!(e.starts_with("E4010"), "{e}");
}

#[test]
fn m40b2_palette_validates_colors() {
    let mut a = IrArena::new();
    let ok = Value::List(vec![Value::Color(0xFF00_00FF), Value::Color(0x00FF_00FF)]);
    match run(&mut a, "palette", vec![pos(ok)]).unwrap() {
        Value::List(v) => assert_eq!(v.len(), 2),
        other => panic!("not a list: {other}"),
    }
    let e = run(&mut a, "palette", vec![pos(Value::List(vec![]))]).unwrap_err();
    assert!(e.starts_with("E5342"), "{e}");
    let bad = Value::List(vec![Value::Color(0xFF00_00FF), Value::Int(3)]);
    let e = run(&mut a, "palette", vec![pos(bad)]).unwrap_err();
    assert!(e.starts_with("E5342"), "{e}");
}
