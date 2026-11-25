//! Firme tipizzate delle primitive standard di Forma (M-05).

use crate::types::{FnParamSig, FnSig, SpecialBuiltin, Ty};
use forma_units::Dim;

fn p(name: &str, ty: Ty) -> FnParamSig {
    FnParamSig {
        name: name.to_string(),
        ty,
        has_default: false,
    }
}

fn p_opt(name: &str, ty: Ty) -> FnParamSig {
    FnParamSig {
        name: name.to_string(),
        ty,
        has_default: true,
    }
}

pub fn builtin_type(name: &str) -> Option<Ty> {
    match name {
        "PI" | "TAU" => Some(Ty::Qty(Dim::ANGLE)),
        _ => None,
    }
}

pub fn builtin_sig(name: &str) -> Option<FnSig> {
    let len = Ty::Qty(Dim::LENGTH);
    let ang = Ty::Qty(Dim::ANGLE);
    let solid_list = Ty::List(Box::new(Ty::Solid));

    let sig = match name {
        // Primitive solide 3D
        "box" => FnSig {
            params: vec![p("x", len.clone()), p("y", len.clone()), p("z", len.clone())],
            ret: Ty::Solid,
            special: None,
        },
        "cube" => FnSig {
            params: vec![p("size", len.clone())],
            ret: Ty::Solid,
            special: None,
        },
        "cylinder" => FnSig {
            params: vec![p("r", len.clone()), p("h", len.clone())],
            ret: Ty::Solid,
            special: None,
        },
        "sphere" => FnSig {
            params: vec![p("r", len.clone())],
            ret: Ty::Solid,
            special: None,
        },
        "cone" => FnSig {
            params: vec![
                p("r1", len.clone()),
                p("r2", len.clone()),
                p("h", len.clone()),
            ],
            ret: Ty::Solid,
            special: None,
        },
        "torus" => FnSig {
            params: vec![p("major_r", len.clone()), p("minor_r", len.clone())],
            ret: Ty::Solid,
            special: None,
        },
        "extrude" => FnSig {
            params: vec![p("profile", Ty::Solid), p("h", len.clone())],
            ret: Ty::Solid,
            special: None,
        },
        "revolve" => FnSig {
            params: vec![p("profile", Ty::Solid), p_opt("angle", ang.clone())],
            ret: Ty::Solid,
            special: None,
        },
        "loft" | "sweep" => FnSig {
            params: vec![p("profiles", solid_list.clone())],
            ret: Ty::Solid,
            special: None,
        },

        // Operazioni booleane e modifiche
        "union" | "difference" | "intersection" | "hull" => FnSig {
            params: vec![p("solids", solid_list)],
            ret: Ty::Solid,
            special: None,
        },
        "fillet" | "chamfer" => FnSig {
            params: vec![p("solid", Ty::Solid), p("r", len.clone())],
            ret: Ty::Solid,
            special: None,
        },
        "shell" | "offset" => FnSig {
            params: vec![p("solid", Ty::Solid), p("thickness", len.clone())],
            ret: Ty::Solid,
            special: None,
        },

        // Trasformazioni
        "translate" => FnSig {
            params: vec![
                p("solid", Ty::Solid),
                p("x", len.clone()),
                p("y", len.clone()),
                p("z", len.clone()),
            ],
            ret: Ty::Solid,
            special: None,
        },
        "rotate" => FnSig {
            params: vec![
                p("solid", Ty::Solid),
                p("x", ang.clone()),
                p("y", ang.clone()),
                p("z", ang.clone()),
            ],
            ret: Ty::Solid,
            special: None,
        },
        "scale" => FnSig {
            params: vec![
                p("solid", Ty::Solid),
                p("x", Ty::Num),
                p("y", Ty::Num),
                p("z", Ty::Num),
            ],
            ret: Ty::Solid,
            special: None,
        },
        "mirror" => FnSig {
            params: vec![p("solid", Ty::Solid), p("normal", Ty::Vec3)],
            ret: Ty::Solid,
            special: None,
        },
        "center" | "align" => FnSig {
            params: vec![p("solid", Ty::Solid)],
            ret: Ty::Solid,
            special: None,
        },

        // Vettori e trigonometria
        "vec2" => FnSig {
            params: vec![p("x", len.clone()), p("y", len.clone())],
            ret: Ty::Vec2,
            special: None,
        },
        "vec3" => FnSig {
            params: vec![p("x", len.clone()), p("y", len.clone()), p("z", len)],
            ret: Ty::Vec3,
            special: None,
        },
        "sin" | "cos" | "tan" => FnSig {
            params: vec![p("angle", ang.clone())],
            ret: Ty::Num,
            special: None,
        },
        "asin" | "acos" | "atan" => FnSig {
            params: vec![p("x", Ty::Num)],
            ret: ang.clone(),
            special: None,
        },
        "atan2" => FnSig {
            params: vec![p("y", Ty::Num), p("x", Ty::Num)],
            ret: ang,
            special: None,
        },

        // Funzioni matematiche polimorfiche sulle dimensioni
        "sqrt" => FnSig {
            params: vec![p("x", Ty::Num)],
            ret: Ty::Num,
            special: Some(SpecialBuiltin::Sqrt),
        },
        "pow" => FnSig {
            params: vec![p("x", Ty::Num), p("n", Ty::Int)],
            ret: Ty::Num,
            special: Some(SpecialBuiltin::Pow),
        },
        "abs" | "floor" | "ceil" | "round" => FnSig {
            params: vec![p("x", Ty::Num)],
            ret: Ty::Num,
            special: Some(SpecialBuiltin::Abs),
        },
        "min" | "max" => FnSig {
            params: vec![p("a", Ty::Num), p("b", Ty::Num)],
            ret: Ty::Num,
            special: Some(SpecialBuiltin::MinMax),
        },
        "clamp" => FnSig {
            params: vec![p("x", Ty::Num), p("lo", Ty::Num), p("hi", Ty::Num)],
            ret: Ty::Num,
            special: Some(SpecialBuiltin::Clamp),
        },

        _ => return None,
    };

    Some(sig)
}