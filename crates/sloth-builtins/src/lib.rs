// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Registro unico dei builtin (M-36, fase 1).
//!
//! Per ora e' solo dati: nessun altro crate lo consuma, ma `sloth-eval` verifica che i nomi
//! coincidano con le liste del resolver. Le firme (`params`) sono `None` finche' la funzione
//! non e' stata migrata; vanno compilate solo dopo averle lette dal codice.

pub mod docs;

/// Tipo di un parametro o di un valore di ritorno.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    BBox,
    Volume,
    Area,
    Mass,
    Any,
    Bool,
    Int,
    Num,
    Str,
    Length,
    Angle,
    Vec2,
    Vec3,
    Shape2,
    Solid,
    Frame,
    List,
    /// Lista (o Vec2/Vec3) di lunghezze: ogni elemento e' un `Length`.
    LengthList,
    /// Lista di `Solid` o `Shape2` (l'omogeneita' la controlla il builtin).
    ShapeList,
    Record,
    /// Campo SDF (`Value::Field`).
    Field,
    /// Colore RGBA (`Value::Color`).
    Color,
}

/// Un parametro. `pos = None` significa che si passa solo col nome.
/// `default = None` significa obbligatorio.
#[derive(Debug, Clone, Copy)]
pub struct Param {
    pub name: &'static str,
    pub kind: Kind,
    pub pos: Option<usize>,
    pub default: Option<&'static str>,
}

impl Param {
    pub const fn req(name: &'static str, kind: Kind, pos: usize) -> Self {
        Self {
            name,
            kind,
            pos: Some(pos),
            default: None,
        }
    }
    pub const fn opt(name: &'static str, kind: Kind, pos: usize, default: &'static str) -> Self {
        Self {
            name,
            kind,
            pos: Some(pos),
            default: Some(default),
        }
    }
    /// Opzionale, solo col nome.
    pub const fn named(name: &'static str, kind: Kind, default: &'static str) -> Self {
        Self {
            name,
            kind,
            pos: None,
            default: Some(default),
        }
    }
    /// Obbligatorio, solo col nome.
    pub const fn named_req(name: &'static str, kind: Kind) -> Self {
        Self {
            name,
            kind,
            pos: None,
            default: None,
        }
    }
}

/// Una firma. `params = None`: funzione dichiarata ma firma non ancora migrata.
#[derive(Debug, Clone, Copy)]
pub struct Sig {
    pub name: &'static str,
    pub module: &'static str,
    pub ret: Kind,
    pub params: Option<&'static [Param]>,
}

const fn m(name: &'static str, module: &'static str, ret: Kind, params: &'static [Param]) -> Sig {
    Sig {
        name,
        module,
        ret,
        params: Some(params),
    }
}

/// Gruppi «esattamente uno di»: il runtime rifiuta sia nessuno sia piu' di uno.
/// Il parametro posizionale del gruppo (se c'e') e' il primo elencato.
pub static ONE_OF: &[(&str, &[&str])] = &[
    ("cylinder", &["d", "r"]),
    ("sphere", &["d", "r"]),
    ("field_sphere", &["d", "r"]),
    ("field_cylinder", &["d", "r"]),
    ("field_capsule", &["d", "r"]),
    ("capsule", &["d", "r"]),
    ("circle", &["d", "r"]),
    ("ngon", &["d", "r"]),
    ("pipe", &["d", "r", "rx"]),
    ("loft", &["h", "at"]),
];

/// Overload oggi registrati con una sola firma `Any`: descrizione a parole,
/// da sostituire con firme tipizzate quando il registro le supportera'.
pub static OVERLOADS: &[(&str, &str)] = &[
    (
        "union",
        "List<Solid> -> Solid | List<Shape2> -> Shape2 | List<Field> -> Field",
    ),
    (
        "intersection",
        "List<Solid> -> Solid | List<Shape2> -> Shape2 | List<Field> -> Field",
    ),
    ("paint", "Solid -> Solid | Field -> Field (color: Color)"),
    (
        "paint_decal",
        "Solid -> Solid | Field -> Field (shape: Shape2, frame: Frame, color: Color, depth?: Length)",
    ),
    (
        "paint_where",
        "Solid -> Solid | Field -> Field (region: Field, color: Color)",
    ),
    (
        "gradient",
        "Solid -> Solid | Field -> Field (from: Color, to: Color)",
    ),
    (
        "paint_by_normal",
        "Solid -> Solid | Field -> Field (dir: Vec3, color: Color)",
    ),
    (
        "paint_cavity",
        "Solid -> Solid | Field -> Field (color: Color)",
    ),
    (
        "paint_curvature",
        "Solid -> Solid | Field -> Field (color: Color)",
    ),
    (
        "paint_noise",
        "Solid -> Solid | Field -> Field (scale: Length, seed: Int, from: Color, to: Color)",
    ),
    (
        "paint_worley",
        "Solid -> Solid | Field -> Field (scale: Length, seed: Int, from: Color, to: Color)",
    ),
    (
        "material",
        "Solid -> Solid | Field -> Field (color: Color, name: Str)",
    ),
    (
        "move",
        "Solid o Field: by Vec3 | Shape2: by Vec2 o Vec3 (x e y)",
    ),
    (
        "rotate",
        "Solid o Field: by Vec3 di angoli | Shape2: by Angle o Vec3 (z)",
    ),
    (
        "scale",
        "Solid o Field: by Num o Vec3 | Shape2: by Num o Vec2",
    ),
    (
        "twist",
        "Solid -> Solid | Field -> Field (stessi parametri)",
    ),
    (
        "taper",
        "Solid -> Solid | Field -> Field (stessi parametri)",
    ),
    ("bend", "Solid -> Solid | Field -> Field (stessi parametri)"),
    (
        "shear",
        "Solid -> Solid | Field -> Field (stessi parametri)",
    ),
    ("wave", "Solid -> Solid | Field -> Field (stessi parametri)"),
    (
        "ffd",
        "Solid -> Solid | Field -> Field (grid: List<List<List<Vec3>>>, bounds?: BBox | [Vec3, Vec3])",
    ),
    (
        "warp",
        "Solid -> Solid | Field -> Field (f: fn(Vec3) -> Vec3, grid?: Int | [Int, Int, Int], bounds?)",
    ),
    (
        "pose",
        "Solid -> Solid | Field -> Field (arm: armature, pose: List | Record, falloff?: Length)",
    ),
    (
        "symmetric",
        "Solid: unione con lo specchio | Field: keep_side=true semispazio >= offset, keep_side=false unione min(f(p), f(mirror(p)))",
    ),
    ("grow", "Solid -> Solid | Field -> Field (by: Length)"),
    ("shrink", "Solid -> Solid | Field -> Field (by: Length)"),
    (
        "polar_pattern",
        "Solid -> Solid | Field -> Field (count: Int, angle?: Angle, axis?: Str|Vec3)",
    ),
    (
        "linear_pattern",
        "Solid: step Vec3 | Field: step lungo un solo asse",
    ),
    ("area", "Solid -> Area | Shape2 -> Area"),
    (
        "slice",
        "List: l, from, to | Solid: s, z (quota) o plane (Frame) -> Shape2",
    ),
    ("ellipse", "size Vec2 (dimensioni totali) | rx, ry (raggi)"),
];

/// Gruppo «uno di» di una funzione, se esiste.
pub fn one_of(name: &str) -> Option<&'static [&'static str]> {
    ONE_OF.iter().find(|(n, _)| *n == name).map(|(_, g)| *g)
}

/// Errore di associazione fra argomenti di una chiamata e parametri di una firma.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindError {
    UnknownName {
        name: String,
        suggestion: Option<&'static str>,
    },
    Duplicate {
        name: String,
    },
    TooManyPositional {
        max: usize,
        got: usize,
    },
    Missing {
        name: &'static str,
    },
    OneOf {
        group: &'static [&'static str],
        given: usize,
    },
}

impl std::fmt::Display for BindError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BindError::UnknownName { name, suggestion } => {
                write!(f, "unknown argument `{name}`")?;
                if let Some(s) = suggestion {
                    write!(f, " (did you mean `{s}`?)")?;
                }
                Ok(())
            }
            BindError::Duplicate { name } => write!(f, "duplicate argument `{name}`"),
            BindError::TooManyPositional { max, got } => {
                write!(
                    f,
                    "too many positional arguments: {got} given, at most {max}"
                )
            }
            BindError::Missing { name } => write!(f, "missing argument `{name}`"),
            BindError::OneOf { group, given } => write!(
                f,
                "exactly one of {} is required, {given} given",
                group
                    .iter()
                    .map(|g| format!("`{g}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }
}

fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut cur = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let sub = prev[j] + usize::from(ca != *cb);
            cur.push(sub.min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

fn closest_param(name: &str, params: &[Param]) -> Option<&'static str> {
    let limit = (name.chars().count() / 3).max(2);
    params
        .iter()
        .map(|p| (edit_distance(name, p.name), p.name))
        .filter(|(d, _)| *d <= limit)
        .min_by_key(|(d, _)| *d)
        .map(|(_, n)| n)
}

/// Associa gli argomenti di una chiamata ai parametri di `sig`.
///
/// `args[i]` e' il nome dell'i-esimo argomento (`None` se posizionale). I posizionali
/// sono contati in ordine fra i soli posizionali, a prescindere dai nominati.
/// Restituisce, per ogni parametro, l'indice dell'argomento assegnato. Non controlla
/// tipi o valori.
pub fn bind_positions(sig: &Sig, args: &[Option<&str>]) -> Result<Vec<Option<usize>>, BindError> {
    let params = sig.params.unwrap_or(&[]);
    let mut slots: Vec<Option<usize>> = vec![None; params.len()];

    for (i, a) in args.iter().enumerate() {
        let Some(name) = *a else { continue };
        let Some(idx) = params.iter().position(|p| p.name == name) else {
            return Err(BindError::UnknownName {
                name: name.to_string(),
                suggestion: closest_param(name, params),
            });
        };
        if slots[idx].is_some() {
            return Err(BindError::Duplicate {
                name: name.to_string(),
            });
        }
        slots[idx] = Some(i);
    }

    let mut order: Vec<usize> = (0..params.len())
        .filter(|&i| params[i].pos.is_some())
        .collect();
    order.sort_by_key(|&i| params[i].pos);
    let n_pos = args.iter().filter(|a| a.is_none()).count();
    if n_pos > order.len() {
        return Err(BindError::TooManyPositional {
            max: order.len(),
            got: n_pos,
        });
    }
    let mut k = 0;
    for (i, a) in args.iter().enumerate() {
        if a.is_some() {
            continue;
        }
        let idx = order[k];
        k += 1;
        if slots[idx].is_some() {
            return Err(BindError::Duplicate {
                name: params[idx].name.to_string(),
            });
        }
        slots[idx] = Some(i);
    }

    for (i, p) in params.iter().enumerate() {
        if p.default.is_none() && slots[i].is_none() {
            return Err(BindError::Missing { name: p.name });
        }
    }

    if let Some(group) = one_of(sig.name) {
        let given = group
            .iter()
            .filter(|g| {
                params
                    .iter()
                    .position(|p| p.name == **g)
                    .is_some_and(|i| slots[i].is_some())
            })
            .count();
        if given != 1 {
            return Err(BindError::OneOf { group, given });
        }
    }
    Ok(slots)
}

/// Valori ammessi dei parametri testuali enumerati semplici: (funzione, parametro, valori).
/// `align` composito (`"left-front-top"`) e `fit` hanno regole proprie e non sono qui.
pub static ENUMS: &[(&str, &str, &[&str])] = &[
    ("trim", "keep", &["above", "below"]),
    ("hollow", "open", &["none", "top", "bottom"]),
    ("hollow", "method", &["bbox", "offset"]),
    ("fillet", "kind", &["convex", "concave", "both"]),
    ("thicken", "side", &["outer", "inner", "both"]),
    ("edges", "dir", &["any", "x", "y", "z"]),
    ("edges", "pos_axis", &["x", "y", "z"]),
    ("edges", "kind", &["any", "convex", "concave"]),
    ("faces", "dir", &["x", "y", "z", "-x", "-y", "-z"]),
    (
        "screw_hole",
        "head",
        &["none", "counterbore", "countersink"],
    ),
    ("screw_hole", "clearance", &["close", "normal", "loose"]),
    ("hole_at", "head", &["none", "counterbore", "countersink"]),
    ("hole_at", "clearance", &["close", "normal", "loose"]),
    ("offset", "join", &["miter", "bevel", "round"]),
    ("symmetric", "axis", &["x", "y", "z"]),
    ("twist", "axis", &["x", "y", "z"]),
    ("taper", "axis", &["x", "y", "z"]),
    ("bend", "axis", &["x", "y", "z"]),
    ("bend", "toward", &["x", "y", "z"]),
    ("draft", "axis", &["x", "y", "z"]),
    ("shear", "axis", &["x", "y", "z"]),
    ("shear", "along", &["x", "y", "z"]),
    ("wave", "axis", &["x", "y", "z"]),
    ("wave", "along", &["x", "y", "z"]),
    ("smooth", "method", &["taubin", "laplace"]),
    ("lattice", "kind", &["gyroid", "schwarz-p", "diamond"]),
    ("lattice", "grade_axis", &["x", "y", "z"]),
    ("split", "axis", &["x", "y", "z"]),
    ("split", "side", &["above", "below"]),
    ("section", "axis", &["x", "y", "z"]),
    ("loft", "interp", &["linear", "smooth"]),
    ("grid_pattern", "align", &["corner", "center"]),
    ("hex_pattern", "align", &["corner", "center"]),
    ("text2d", "align", &["left", "center"]),
];

/// Verifica un valore testuale enumerato. `Ok` anche se la coppia non e' in tabella.
/// L'errore e' un messaggio che elenca i valori validi, con suggerimento.
pub fn check_enum(func: &str, param: &str, value: &str) -> Result<(), String> {
    let Some((_, _, allowed)) = ENUMS.iter().find(|(f, p, _)| *f == func && *p == param) else {
        return Ok(());
    };
    if allowed.contains(&value) {
        return Ok(());
    }
    let hint = allowed
        .iter()
        .filter(|v| edit_distance(v, value) <= 2)
        .min_by_key(|v| edit_distance(v, value));
    let list = allowed
        .iter()
        .map(|v| format!("\"{v}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let mut msg = format!("`{param}` of `{func}` must be one of {list}, got \"{value}\"");
    if let Some(h) = hint {
        msg.push_str(&format!(" (did you mean \"{h}\"?)"));
    }
    Err(msg)
}

/// Punto unico per l'enforce: enum semplici da `ENUMS`, poi `align` composito.
pub fn check_value(func: &str, param: &str, value: &str) -> Result<(), String> {
    if ENUMS.iter().any(|(f, p, _)| *f == func && *p == param) {
        return check_enum(func, param, value);
    }
    if param == "align" {
        return check_align(func, value);
    }
    if param == "fit" {
        return check_fit(func, value);
    }
    Ok(())
}

/// Nomi di accoppiamento validi per `fit` (come `ProcessParams::fit_gap`).
pub const FITS: &[&str] = &["none", "press", "snug", "slide", "loose", "free"];

/// Verifica un `fit` testuale; la forma `Length` non e' una stringa e non passa di qui.
pub fn check_fit(func: &str, value: &str) -> Result<(), String> {
    if FITS.contains(&value) {
        return Ok(());
    }
    let hint = FITS
        .iter()
        .filter(|v| edit_distance(v, value) <= 2)
        .min_by_key(|v| edit_distance(v, value));
    let list = FITS
        .iter()
        .map(|v| format!("\"{v}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let mut msg = format!("`fit` of `{func}` must be one of {list} or a length, got \"{value}\"");
    if let Some(h) = hint {
        msg.push_str(&format!(" (did you mean \"{h}\"?)"));
    }
    Err(msg)
}

/// Verifica un `align` composito (`"left-front-top"`): token noti, al massimo uno per asse.
/// Per i profili 2D (`rect`, `slot2d`, `ellipse`) `bottom`/`top` valgono come asse Y.
pub fn check_align(func: &str, value: &str) -> Result<(), String> {
    const TOKENS: &[&str] = &["center", "left", "right", "front", "back", "bottom", "top"];
    let two_d = matches!(func, "rect" | "slot2d" | "ellipse");
    let mut seen = [false; 3];
    for tok in value.split('-') {
        let axis = match tok {
            "center" => continue,
            "left" | "right" => 0,
            "front" | "back" => 1,
            "bottom" | "top" => {
                if two_d {
                    1
                } else {
                    2
                }
            }
            _ => {
                let hint = TOKENS
                    .iter()
                    .filter(|v| edit_distance(v, tok) <= 2)
                    .min_by_key(|v| edit_distance(v, tok));
                let list = TOKENS.join(", ");
                let mut msg = format!(
                    "`align` of `{func}`: unknown token \"{tok}\" in \"{value}\" (valid: {list}; join with `-`)"
                );
                if let Some(h) = hint {
                    msg.push_str(&format!(" (did you mean \"{h}\"?)"));
                }
                return Err(msg);
            }
        };
        if seen[axis] {
            return Err(format!(
                "`align` of `{func}`: \"{value}\" names the same axis twice (use one of left/right, one of front/back, one of bottom/top)"
            ));
        }
        seen[axis] = true;
    }
    Ok(())
}

/// Firme alternative per i nomi con overload che una sola firma non copre.
/// Tenute fuori da `REGISTRY` per mantenere unici i nomi (resolver, `sync_test`).
pub static ALT_SIGS: &[Sig] = &[
    m(
        "bbox",
        "std::ops",
        Kind::BBox,
        &[Param::req("f", Kind::Field, 0)],
    ),
    m(
        "offset",
        "std::ops",
        Solid,
        &[
            Param::req("shape", Solid, 0),
            Param::req("delta", Length, 1),
            Param::named("quality", Str, "\"normal\""),
            Param::named("cell", Length, "(from quality)"),
        ],
    ),
    m(
        "offset",
        "std::ops",
        Any,
        &[Param::req("shape", Any, 0), Param::req("delta", Length, 1)],
    ),
    m(
        "move",
        "std::ops",
        Any,
        &[Param::req("s", Kind::Field, 0), Param::req("by", Vec3, 1)],
    ),
    m(
        "rotate",
        "std::ops",
        Any,
        &[
            Param::req("s", Kind::Field, 0),
            Param::req("by", Vec3, 1),
            Param::named("pivot", Vec3, "[0, 0, 0]"),
            Param::named("center", Vec3, "[0, 0, 0]"),
        ],
    ),
    m(
        "scale",
        "std::ops",
        Any,
        &[
            Param::req("s", Kind::Field, 0),
            Param::req("by", Kind::Any, 1),
            Param::named("pivot", Vec3, "[0, 0, 0]"),
            Param::named("center", Vec3, "[0, 0, 0]"),
        ],
    ),
    m(
        "slice",
        "std::core",
        Shape2,
        &[
            Param::req("s", Solid, 0),
            Param::opt("z", Length, 1, "(or plane)"),
            Param::named("plane", Frame, "(or z)"),
        ],
    ),
    m(
        "move",
        "std::ops",
        Any,
        &[Param::req("s", Shape2, 0), Param::req("by", Vec2, 1)],
    ),
    m(
        "move",
        "std::ops",
        Any,
        &[Param::req("s", Shape2, 0), Param::req("by", Vec3, 1)],
    ),
    m(
        "rotate",
        "std::ops",
        Any,
        &[Param::req("s", Shape2, 0), Param::req("by", Angle, 1)],
    ),
    m(
        "rotate",
        "std::ops",
        Any,
        &[Param::req("s", Shape2, 0), Param::req("by", Vec3, 1)],
    ),
    m(
        "ellipse",
        "std::shapes",
        Shape2,
        &[
            Param::req("rx", Length, 0),
            Param::req("ry", Length, 1),
            Param::named("segments", Int, "auto"),
        ],
    ),
    m(
        "area",
        "std::measure",
        Kind::Area,
        &[Param::req("s", Shape2, 0)],
    ),
    m(
        "twist",
        "std::ops",
        Kind::Field,
        &[
            Param::req("s", Kind::Field, 0),
            Param::req("angle", Kind::Angle, 1),
            Param::opt("over", Kind::Length, 2, "(extent along axis)"),
            Param::named("axis", Kind::Str, "\"z\""),
            Param::named("center", Kind::Any, "(origin)"),
        ],
    ),
    m(
        "taper",
        "std::ops",
        Kind::Field,
        &[
            Param::req("s", Kind::Field, 0),
            Param::req("scale_end", Kind::Any, 1),
            Param::opt("over", Kind::Length, 2, "(extent along axis)"),
            Param::named("axis", Kind::Str, "\"z\""),
            Param::named("center", Kind::Any, "(origin)"),
        ],
    ),
    m(
        "bend",
        "std::ops",
        Kind::Field,
        &[
            Param::req("s", Kind::Field, 0),
            Param::req("angle", Kind::Angle, 1),
            Param::opt("over", Kind::Length, 2, "(extent along axis)"),
            Param::named("axis", Kind::Str, "\"z\""),
            Param::named("toward", Kind::Str, "\"x\" (\"y\" if axis is x)"),
            Param::named("center", Kind::Any, "(origin)"),
        ],
    ),
    m(
        "shear",
        "std::ops",
        Kind::Field,
        &[
            Param::req("s", Kind::Field, 0),
            Param::req("angle", Kind::Angle, 1),
            Param::named("axis", Kind::Str, "\"z\""),
            Param::named("along", Kind::Str, "\"x\" (\"y\" if axis is x)"),
            Param::named("center", Kind::Any, "(origin)"),
        ],
    ),
    m(
        "wave",
        "std::ops",
        Kind::Field,
        &[
            Param::req("s", Kind::Field, 0),
            Param::req("amp", Kind::Length, 1),
            Param::req("period", Kind::Length, 2),
            Param::named("axis", Kind::Str, "\"z\""),
            Param::named("along", Kind::Str, "\"x\" (\"y\" if axis is x)"),
            Param::named("center", Kind::Any, "(origin)"),
        ],
    ),
    m(
        "symmetric",
        "std::ops",
        Any,
        &[
            Param::req("s", Kind::Field, 0),
            Param::opt("axis", Str, 1, "\"x\""),
            Param::named("offset", Length, "0mm"),
            Param::named("keep_side", Bool, "true"),
        ],
    ),
    m(
        "grow",
        "std::ops",
        Kind::Field,
        &[Param::req("s", Kind::Field, 0), Param::req("by", Length, 1)],
    ),
    m(
        "shrink",
        "std::ops",
        Kind::Field,
        &[Param::req("s", Kind::Field, 0), Param::req("by", Length, 1)],
    ),
    m(
        "polar_pattern",
        "std::pattern",
        Kind::Field,
        &[
            Param::req("s", Kind::Field, 0),
            Param::req("count", Int, 1),
            Param::opt("angle", Angle, 2, "360deg"),
            Param::opt("axis", Any, 3, "\"z\""),
        ],
    ),
    m(
        "linear_pattern",
        "std::pattern",
        Any,
        &[
            Param::req("s", Kind::Field, 0),
            Param::req("count", Int, 1),
            Param::req("step", Vec3, 2),
        ],
    ),
    m(
        "paint_decal",
        "std::ops",
        Kind::Field,
        &[
            Param::req("target", Kind::Field, 0),
            Param::req("shape", Shape2, 1),
            Param::req("frame", Frame, 2),
            Param::named_req("color", Kind::Color),
            Param::named("depth", Length, "2mm"),
        ],
    ),
    m(
        "paint_where",
        "std::ops",
        Kind::Field,
        &[
            Param::req("s", Kind::Field, 0),
            Param::req("region", Kind::Field, 1),
            Param::req("color", Kind::Color, 2),
        ],
    ),
    m(
        "gradient",
        "std::ops",
        Kind::Field,
        &[
            Param::req("target", Kind::Field, 0),
            Param::named_req("from", Kind::Color),
            Param::named_req("to", Kind::Color),
            Param::named("axis", Str, "\"z\""),
            Param::named("p0", Vec3, "(none)"),
            Param::named("p1", Vec3, "(none)"),
        ],
    ),
    m(
        "paint_by_normal",
        "std::ops",
        Kind::Field,
        &[
            Param::req("target", Kind::Field, 0),
            Param::named_req("dir", Vec3),
            Param::named_req("color", Kind::Color),
            Param::named("angle", Angle, "45deg"),
        ],
    ),
    m(
        "paint_cavity",
        "std::ops",
        Kind::Field,
        &[
            Param::req("target", Kind::Field, 0),
            Param::named_req("color", Kind::Color),
            Param::named("threshold", Num, "0.08"),
        ],
    ),
    m(
        "paint_curvature",
        "std::ops",
        Kind::Field,
        &[
            Param::req("target", Kind::Field, 0),
            Param::named_req("color", Kind::Color),
            Param::named("convex", Bool, "true"),
            Param::named("threshold", Num, "0.08"),
        ],
    ),
    m(
        "paint_noise",
        "std::ops",
        Kind::Field,
        &[
            Param::req("target", Kind::Field, 0),
            Param::named_req("scale", Length),
            Param::named_req("seed", Int),
            Param::named_req("from", Kind::Color),
            Param::named_req("to", Kind::Color),
        ],
    ),
    m(
        "paint_worley",
        "std::ops",
        Kind::Field,
        &[
            Param::req("target", Kind::Field, 0),
            Param::named_req("scale", Length),
            Param::named_req("seed", Int),
            Param::named_req("from", Kind::Color),
            Param::named_req("to", Kind::Color),
        ],
    ),
    m(
        "anchor",
        "std::ops",
        Frame,
        &[Param::req("s", Kind::Field, 0), Param::req("name", Str, 1)],
    ),
    m(
        "with_anchor",
        "std::ops",
        Kind::Field,
        &[
            Param::req("s", Kind::Field, 0),
            Param::req("name", Str, 1),
            Param::req("at", Frame, 2),
        ],
    ),
    m(
        "attach",
        "std::ops",
        Kind::Field,
        &[
            Param::req("child", Kind::Field, 0),
            Param::req("to", Frame, 1),
            Param::opt("from", Any, 2, "\"bottom\""),
            Param::opt("offset", Any, 3, "none"),
            Param::opt("spin", Angle, 4, "0deg"),
        ],
    ),
    m(
        "anchors",
        "std::ops",
        List,
        &[Param::req("s", Kind::Field, 0)],
    ),
    m(
        "has_anchor",
        "std::ops",
        Bool,
        &[Param::req("s", Kind::Field, 0), Param::req("name", Str, 1)],
    ),
    m(
        "ground",
        "std::ops",
        Kind::Field,
        &[
            Param::req("s", Kind::Field, 0),
            Param::named("z", Length, "0mm"),
        ],
    ),
    m(
        "place_on",
        "std::ops",
        Kind::Field,
        &[
            Param::req("child", Kind::Field, 0),
            Param::req("target", Kind::Field, 1),
            Param::opt("from", Any, 2, "\"bottom\""),
            Param::opt("to", Any, 3, "\"top\""),
            Param::opt("offset", Any, 4, "none"),
            Param::opt("spin", Angle, 5, "0deg"),
        ],
    ),
    m(
        "rotate_to",
        "std::ops",
        Kind::Field,
        &[
            Param::req("s", Kind::Field, 0),
            Param::req("from", Any, 1),
            Param::req("to", Any, 2),
            Param::named("about", Vec3, "[0mm, 0mm, 0mm]"),
        ],
    ),
    m(
        "look_at",
        "std::ops",
        Kind::Field,
        &[
            Param::req("s", Kind::Field, 0),
            Param::req("target", Vec3, 1),
            Param::named("forward", Any, "[0, 1, 0]"),
            Param::named("up", Any, "[0, 0, 1]"),
        ],
    ),
    m(
        "instances",
        "std::ops",
        Kind::Field,
        &[
            Param::req("target", Kind::Field, 0),
            Param::req("frames", List, 1),
            Param::named("k", Length, "0.01mm"),
        ],
    ),
    m(
        "ffd",
        "std::ops",
        Kind::Field,
        &[
            Param::req("s", Kind::Field, 0),
            Param::req("grid", Kind::List, 1),
            Param::named("bounds", Kind::Any, "(extent of s)"),
        ],
    ),
    m(
        "warp",
        "std::ops",
        Kind::Field,
        &[
            Param::req("s", Kind::Field, 0),
            Param::req("f", Kind::Any, 1),
            Param::named("grid", Kind::Any, "[5, 5, 5]"),
            Param::named("bounds", Kind::Any, "(extent of s)"),
        ],
    ),
    m(
        "pose",
        "std::ops",
        Kind::Field,
        &[
            Param::req("s", Kind::Field, 0),
            Param::req("arm", Kind::Any, 1),
            Param::req("pose", Kind::Any, 2),
            Param::named("falloff", Kind::Length, "(mean bone length)"),
        ],
    ),
];

/// Tutte le firme di un nome: quella di `REGISTRY` e le alternative.
pub fn find_all(name: &str) -> impl Iterator<Item = &'static Sig> + '_ {
    REGISTRY
        .iter()
        .chain(ALT_SIGS.iter())
        .filter(move |s| s.name == name)
}

/// Come `bind_positions`, ma riesce se almeno una firma del nome si lega.
/// Se nessuna si lega restituisce l'errore della prima; per un nome
/// sconosciuto restituisce `Ok` con un vettore vuoto.
pub fn bind_any(name: &str, args: &[Option<&str>]) -> Result<Vec<Option<usize>>, BindError> {
    let mut first_err = None;
    for sig in find_all(name) {
        match bind_positions(sig, args) {
            Ok(v) => return Ok(v),
            Err(e) => {
                if first_err.is_none() {
                    first_err = Some(e);
                }
            }
        }
    }
    match first_err {
        Some(e) => Err(e),
        None => Ok(Vec::new()),
    }
}

/// Visibilita' di un builtin (D-59). Il limite di D-21 conta i soli `Visible`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    /// Compare nella guida e nella Language Card.
    Visible,
    /// Bersaglio di una riscrittura di `sloth-lower`: resta chiamabile, non si insegna.
    Internal,
    /// Alias 1.x con una forma 2.0 equivalente: avviso `SLO-D0001`.
    Deprecated,
}

impl Visibility {
    pub const fn as_str(self) -> &'static str {
        match self {
            Visibility::Visible => "visible",
            Visibility::Internal => "internal",
            Visibility::Deprecated => "deprecated",
        }
    }
}

/// Bersagli delle riscritture (D-59).
pub static INTERNAL: &[&str] = &["hole_at", "place_on", "variable_fillet", "gradient"];

/// `(alias 1.x, forma 2.0 canonica)`.
pub static DEPRECATED: &[(&str, &str)] = &[
    ("linear_pattern", "s.repeat(n, step: [dx, dy, dz])"),
    ("polar_pattern", "s.repeat(n, around: z)"),
    ("grid_pattern", "s.repeat(nx, ny, step: [dx, dy])"),
    ("hex_pattern", "s.repeat(nx, ny, step: d, hex: true)"),
    ("path_pattern", "s.repeat(n, along: path)"),
    ("spherical_pattern", "s.repeat(n, on: sphere(r: radius))"),
    ("surface_pattern", "item.repeat(n, on: surface, seed: k)"),
    ("scatter", "s.repeat(n, within: [min, max], seed: k)"),
    ("scatter_surface", "item.repeat(n, on: surface, seed: k)"),
    ("instances", "s.repeat(at: frames)"),
    ("screw_hole", "s.hole(\"M3\", at: points, depth: d)"),
    (
        "heat_insert_hole",
        "s.hole(\"M3\", at: points, insert: true)",
    ),
    (
        "nut_trap",
        "fastener(\"M3\") with an explicit hexagonal pocket",
    ),
];

/// Visibilita' di un nome (`Visible` se non elencato).
pub fn visibility(name: &str) -> Visibility {
    if INTERNAL.contains(&name) {
        Visibility::Internal
    } else if replacement(name).is_some() {
        Visibility::Deprecated
    } else {
        Visibility::Visible
    }
}

/// Forma 2.0 di un alias deprecato.
pub fn replacement(name: &str) -> Option<&'static str> {
    DEPRECATED.iter().find(|d| d.0 == name).map(|d| d.1)
}

/// Cerca una firma per nome.
pub fn find(name: &str) -> Option<&'static Sig> {
    REGISTRY.iter().find(|s| s.name == name)
}

use Kind::{Angle, Any, Bool, Frame, Int, Length, List, Num, Record, Shape2, Solid, Str, Vec3};

use Kind::Vec2;

pub static REGISTRY: &[Sig] = &[
    // std::core
    m("abs", "std::core", Any, &[Param::req("x", Any, 0)]),
    m("sign", "std::core", Int, &[Param::req("x", Any, 0)]),
    m(
        "min",
        "std::core",
        Any,
        &[
            Param::req("a", Any, 0),
            Param::opt("b", Any, 1, "(omit: argument is a list)"),
        ],
    ),
    m(
        "max",
        "std::core",
        Any,
        &[
            Param::req("a", Any, 0),
            Param::opt("b", Any, 1, "(omit: argument is a list)"),
        ],
    ),
    m(
        "clamp",
        "std::core",
        Any,
        &[
            Param::req("x", Any, 0),
            Param::req("lo", Any, 1),
            Param::req("hi", Any, 2),
        ],
    ),
    m("sqrt", "std::core", Any, &[Param::req("x", Any, 0)]),
    m(
        "pow",
        "std::core",
        Any,
        &[Param::req("x", Any, 0), Param::req("n", Int, 1)],
    ),
    m("sin", "std::core", Num, &[Param::req("a", Angle, 0)]),
    m("cos", "std::core", Num, &[Param::req("a", Angle, 0)]),
    m("tan", "std::core", Num, &[Param::req("a", Angle, 0)]),
    m("asin", "std::core", Angle, &[Param::req("x", Num, 0)]),
    m("acos", "std::core", Angle, &[Param::req("x", Num, 0)]),
    m("atan", "std::core", Angle, &[Param::req("x", Num, 0)]),
    m(
        "atan2",
        "std::core",
        Angle,
        &[Param::req("y", Any, 0), Param::req("x", Any, 1)],
    ),
    m("floor", "std::core", Int, &[Param::req("x", Any, 0)]),
    m("ceil", "std::core", Int, &[Param::req("x", Any, 0)]),
    m("round", "std::core", Int, &[Param::req("x", Any, 0)]),
    m(
        "round_to",
        "std::core",
        Any,
        &[Param::req("x", Any, 0), Param::req("step", Any, 1)],
    ),
    m(
        "lerp",
        "std::core",
        Any,
        &[
            Param::req("a", Any, 0),
            Param::req("b", Any, 1),
            Param::req("t", Num, 2),
        ],
    ),
    m(
        "range",
        "std::core",
        List,
        &[
            Param::req("start", Any, 0),
            Param::opt("stop", Any, 1, "(one arg: stop)"),
            Param::opt("step", Any, 2, "1"),
        ],
    ),
    m(
        "linspace",
        "std::core",
        List,
        &[
            Param::req("start", Any, 0),
            Param::req("stop", Any, 1),
            Param::req("count", Int, 2),
        ],
    ),
    m("len", "std::core", Int, &[Param::req("x", Any, 0)]),
    m("sum", "std::core", Any, &[Param::req("l", List, 0)]),
    m("reverse", "std::core", Any, &[Param::req("l", Any, 0)]),
    m(
        "concat",
        "std::core",
        List,
        &[Param::req("a", List, 0), Param::req("b", List, 1)],
    ),
    m("flatten", "std::core", List, &[Param::req("l", List, 0)]),
    m(
        "map",
        "std::core",
        List,
        &[Param::req("l", Any, 0), Param::req("f", Any, 1)],
    ),
    m(
        "filter",
        "std::core",
        List,
        &[Param::req("l", Any, 0), Param::req("f", Any, 1)],
    ),
    m(
        "fold",
        "std::core",
        Any,
        &[
            Param::req("l", Any, 0),
            Param::req("init", Any, 1),
            Param::req("f", Any, 2),
        ],
    ),
    m(
        "zip",
        "std::core",
        List,
        &[Param::req("a", List, 0), Param::req("b", List, 1)],
    ),
    m("enumerate", "std::core", List, &[Param::req("l", List, 0)]),
    m(
        "sort",
        "std::core",
        List,
        &[Param::req("l", List, 0), Param::named("desc", Any, "false")],
    ),
    m(
        "polar",
        "std::core",
        Any,
        &[Param::req("r", Any, 0), Param::req("angle", Angle, 1)],
    ),
    m(
        "cylindrical",
        "std::core",
        Any,
        &[
            Param::req("r", Any, 0),
            Param::req("angle", Angle, 1),
            Param::req("z", Any, 2),
        ],
    ),
    m(
        "slice",
        "std::core",
        List,
        &[
            Param::req("l", List, 0),
            Param::req("from", Int, 1),
            Param::req("to", Int, 2),
        ],
    ),
    m(
        "rand",
        "std::core",
        Num,
        &[Param::req("seed", Int, 0), Param::req("index", Int, 1)],
    ),
    m("str", "std::core", Str, &[Param::req("x", Any, 0)]),
    m(
        "vec2",
        "std::core",
        Vec2,
        &[Param::req("x", Any, 0), Param::req("y", Any, 1)],
    ),
    m(
        "vec3",
        "std::core",
        Vec3,
        &[
            Param::req("x", Any, 0),
            Param::req("y", Any, 1),
            Param::req("z", Any, 2),
        ],
    ),
    m(
        "dot",
        "std::core",
        Any,
        &[Param::req("a", Any, 0), Param::req("b", Any, 1)],
    ),
    m(
        "cross",
        "std::core",
        Vec3,
        &[Param::req("a", Vec3, 0), Param::req("b", Vec3, 1)],
    ),
    m("norm", "std::core", Any, &[Param::req("v", Any, 0)]),
    m("normalize", "std::core", Any, &[Param::req("v", Any, 0)]),
    m(
        "distance",
        "std::core",
        Any,
        &[Param::req("a", Any, 0), Param::req("b", Any, 1)],
    ),
    m(
        "angle_between",
        "std::core",
        Angle,
        &[Param::req("a", Any, 0), Param::req("b", Any, 1)],
    ),
    // std::shapes
    m(
        "box",
        "std::shapes",
        Solid,
        &[
            Param::req("size", Any, 0),
            Param::opt("align", Str, 1, "\"bottom\""),
        ],
    ),
    m(
        "cylinder",
        "std::shapes",
        Solid,
        &[
            Param::req("h", Length, 0),
            Param::opt("d", Length, 1, "(or r)"),
            Param::named("r", Length, "(or d)"),
            Param::named("d2", Length, "= d"),
            Param::named("r2", Length, "= r"),
            Param::named("segments", Int, "auto"),
            Param::named("align", Str, "\"bottom\""),
        ],
    ),
    m(
        "sphere",
        "std::shapes",
        Solid,
        &[
            Param::opt("d", Length, 0, "(or r)"),
            Param::named("r", Length, "(or d)"),
            Param::named("segments", Int, "auto"),
            Param::named("align", Str, "\"bottom\""),
        ],
    ),
    m(
        "torus",
        "std::shapes",
        Solid,
        &[
            Param::req("major_r", Length, 0),
            Param::req("minor_r", Length, 1),
            Param::opt("align", Str, 2, "\"bottom\""),
            Param::named("segments", Int, "auto"),
        ],
    ),
    m(
        "capsule",
        "std::shapes",
        Solid,
        &[
            Param::req("h", Length, 0),
            Param::opt("d", Length, 1, "(or r)"),
            Param::named("r", Length, "(or d)"),
            Param::named("segments", Int, "auto"),
            Param::named("align", Str, "\"bottom\""),
        ],
    ),
    m(
        "polyhedron",
        "std::shapes",
        Solid,
        &[Param::req("points", List, 0), Param::req("faces", List, 1)],
    ),
    m(
        "mesh",
        "std::shapes",
        Solid,
        &[
            Param::req("path", Str, 0),
            Param::opt("scale", Num, 1, "1"),
            Param::opt("unit", Str, 2, "\"mm\""),
        ],
    ),
    m(
        "rect",
        "std::shapes",
        Shape2,
        &[
            Param::req("size", Any, 0),
            Param::opt("align", Str, 1, "\"center\""),
            Param::named("r", Length, "0mm"),
        ],
    ),
    m(
        "circle",
        "std::shapes",
        Shape2,
        &[
            Param::opt("d", Length, 0, "(or r)"),
            Param::named("r", Length, "(or d)"),
            Param::named("segments", Int, "auto"),
        ],
    ),
    m(
        "ellipse",
        "std::shapes",
        Shape2,
        &[
            Param::opt("size", Vec2, 0, "(or rx, ry)"),
            Param::opt("ry", Length, 1, "(with rx)"),
            Param::named("rx", Length, "(with ry)"),
            Param::named("segments", Int, "auto"),
        ],
    ),
    m(
        "ngon",
        "std::shapes",
        Shape2,
        &[
            Param::req("n", Int, 0),
            Param::opt("d", Length, 1, "(or r)"),
            Param::named("r", Length, "(or d)"),
            Param::named("circumscribed", Bool, "false"),
        ],
    ),
    m(
        "polygon",
        "std::shapes",
        Shape2,
        &[
            Param::req("points", Any, 0),
            Param::opt("holes", Any, 1, "none"),
        ],
    ),
    m(
        "slot2d",
        "std::shapes",
        Shape2,
        &[
            Param::req("length", Length, 0),
            Param::req("width", Length, 1),
            Param::opt("align", Str, 2, "\"center\""),
        ],
    ),
    // std::ops
    m(
        "union",
        "std::ops",
        Any,
        &[Param::req("l", Kind::ShapeList, 0)],
    ),
    m(
        "intersection",
        "std::ops",
        Any,
        &[Param::req("l", Kind::ShapeList, 0)],
    ),
    m("hull", "std::ops", Solid, &[Param::req("l", List, 0)]),
    m(
        "path",
        "std::shapes",
        Any,
        &[
            Param::req("points", List, 0),
            Param::named("closed", Bool, "false"),
        ],
    ),
    m(
        "spline",
        "std::shapes",
        Any,
        &[
            Param::req("points", List, 0),
            Param::named("closed", Bool, "false"),
            Param::named("segments", Int, "8"),
        ],
    ),
    m(
        "arc",
        "std::shapes",
        Any,
        &[
            Param::req("r", Length, 0),
            Param::req("angle", Angle, 1),
            Param::named("start", Angle, "0deg"),
            Param::named("segments", Int, "auto"),
        ],
    ),
    m(
        "helix",
        "std::shapes",
        Any,
        &[
            Param::req("r", Length, 0),
            Param::req("pitch", Length, 1),
            Param::req("turns", Num, 2),
            Param::named("segments", Int, "auto"),
        ],
    ),
    m(
        "offset_path",
        "std::shapes",
        Any,
        &[
            Param::req("path", Any, 0),
            Param::req("delta", Length, 1),
            Param::named("join", Str, "\"miter\""),
            Param::named("up", Any, "auto"),
            Param::named("segments", Int, "auto"),
        ],
    ),
    m(
        "sweep",
        "std::ops",
        Solid,
        &[
            Param::req("profile", Shape2, 0),
            Param::req("path", Any, 1),
            Param::named("twist", Angle, "0deg"),
            Param::named("scale", Any, "1"),
            Param::named(
                "guide",
                Any,
                "(open Path3 rail: scales the profile to follow it)",
            ),
        ],
    ),
    m(
        "pipe",
        "std::ops",
        Solid,
        &[
            Param::req("path", Any, 0),
            Param::opt("d", Length, 1, "(or r / rx,ry)"),
            Param::named("r", Length, "(or d / rx,ry)"),
            Param::named("rx", Length, "(elliptical x semi-axis, requires ry)"),
            Param::named("ry", Length, "(elliptical y semi-axis, requires rx)"),
            Param::named("segments", Int, "auto"),
            Param::named("r_end", Length, "(tapered tube: radius at the end)"),
            Param::named("r_at", List, "(ramp node positions in 0..1, with r_mid)"),
            Param::named("r_mid", List, "(radius at each ramp node)"),
            Param::named("rx_end", Length, "(= rx)"),
            Param::named("ry_end", Length, "(= ry)"),
            Param::named(
                "quality",
                Any,
                "draft | normal | fine (only with r_end/rx_end)",
            ),
            Param::named("cell", Length, "auto (only with r_end/rx_end)"),
        ],
    ),
    m(
        "loft",
        "std::ops",
        Solid,
        &[
            Param::req("sections", List, 0),
            Param::opt("h", Length, 1, "(or at)"),
            Param::named("at", Kind::LengthList, "(or h)"),
            Param::named("interp", Str, "\"linear\""),
            Param::named("samples", Int, "auto"),
            Param::named("steps", Int, "8"),
            Param::named("guide", Any, "(open Path3 rail that scales the sections)"),
        ],
    ),
    m("cutter", "std::ops", Solid, &[Param::req("s", Solid, 0)]),
    m(
        "move",
        "std::ops",
        Any,
        &[Param::req("s", Solid, 0), Param::req("by", Vec3, 1)],
    ),
    m(
        "rotate",
        "std::ops",
        Any,
        &[
            Param::req("s", Solid, 0),
            Param::req("by", Vec3, 1),
            Param::named("pivot", Vec3, "[0, 0, 0]"),
            Param::named("center", Vec3, "[0, 0, 0]"),
        ],
    ),
    m(
        "rotate_about",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("angle", Angle, 1),
            Param::req("axis", Vec3, 2),
            Param::opt("pivot", Vec3, 3, "origin"),
        ],
    ),
    m(
        "scale",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("by", Kind::Any, 1),
            Param::named("pivot", Vec3, "[0, 0, 0]"),
            Param::named("center", Vec3, "[0, 0, 0]"),
        ],
    ),
    m(
        "mirror",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("normal", Vec3, 1),
            Param::named("offset", Length, "0mm"),
        ],
    ),
    m(
        "symmetric",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::opt("axis", Str, 1, "\"x\""),
            Param::named("offset", Length, "0mm"),
        ],
    ),
    m(
        "split",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("offset", Length, 1),
            Param::named("axis", Str, "\"z\""),
            Param::named("side", Str, "\"above\""),
            Param::named("anchors", Bool, "false"),
        ],
    ),
    m(
        "section",
        "std::core",
        Shape2,
        &[
            Param::req("s", Solid, 0),
            Param::req("offset", Length, 1),
            Param::named("axis", Str, "\"z\""),
        ],
    ),
    m(
        "to_frame",
        "std::ops",
        Solid,
        &[Param::req("s", Solid, 0), Param::req("at", Frame, 1)],
    ),
    m("bbox", "std::ops", Kind::BBox, &[Param::req("s", Solid, 0)]),
    m(
        "anchor",
        "std::ops",
        Frame,
        &[Param::req("s", Solid, 0), Param::req("name", Str, 1)],
    ),
    m(
        "with_anchor",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("name", Str, 1),
            Param::req("at", Frame, 2),
        ],
    ),
    m("anchors", "std::ops", List, &[Param::req("s", Solid, 0)]),
    m(
        "has_anchor",
        "std::ops",
        Bool,
        &[Param::req("s", Solid, 0), Param::req("name", Str, 1)],
    ),
    m(
        "ground",
        "std::ops",
        Solid,
        &[Param::req("s", Solid, 0), Param::named("z", Length, "0mm")],
    ),
    m(
        "place_on",
        "std::ops",
        Solid,
        &[
            Param::req("child", Solid, 0),
            Param::req("target", Solid, 1),
            Param::opt("from", Any, 2, "\"bottom\""),
            Param::opt("to", Any, 3, "\"top\""),
            Param::opt("offset", Any, 4, "none"),
            Param::opt("spin", Angle, 5, "0deg"),
        ],
    ),
    m(
        "rotate_to",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("from", Any, 1),
            Param::req("to", Any, 2),
            Param::named("about", Vec3, "[0mm, 0mm, 0mm]"),
        ],
    ),
    m(
        "look_at",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("target", Vec3, 1),
            Param::named("forward", Any, "[0, 1, 0]"),
            Param::named("up", Any, "[0, 0, 1]"),
        ],
    ),
    m(
        "frame",
        "std::ops",
        Frame,
        &[
            Param::opt("origin", Vec3, 0, "origin"),
            Param::opt("x", Vec3, 1, "[1,0,0]"),
            Param::opt("z", Vec3, 2, "[0,0,1]"),
        ],
    ),
    m(
        "shift",
        "std::ops",
        Frame,
        &[Param::req("f", Frame, 0), Param::req("by", Vec3, 1)],
    ),
    m(
        "attach",
        "std::ops",
        Solid,
        &[
            Param::req("child", Solid, 0),
            Param::req("to", Frame, 1),
            Param::opt("from", Any, 2, "\"bottom\""),
            Param::opt("offset", Any, 3, "none"),
            Param::opt("spin", Angle, 4, "0deg"),
        ],
    ),
    m(
        "mate_coaxial",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("from", Frame, 1),
            Param::req("to", Frame, 2),
            Param::named("offset", Length, "0mm"),
        ],
    ),
    m(
        "mate_coplanar",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("from", Frame, 1),
            Param::req("to", Frame, 2),
            Param::named("gap", Length, "0mm"),
            Param::named("flip", Bool, "true"),
        ],
    ),
    m(
        "check_interferences",
        "std::measure",
        List,
        &[
            Param::req("solids", List, 0),
            Param::named("tolerance", Length, "0.01mm"),
        ],
    ),
    m(
        "offset",
        "std::ops",
        Shape2,
        &[
            Param::req("shape", Shape2, 0),
            Param::req("delta", Length, 1),
            Param::opt("join", Str, 2, "\"miter\""),
        ],
    ),
    m(
        "round2",
        "std::ops",
        Shape2,
        &[Param::req("shape", Shape2, 0), Param::req("r", Length, 1)],
    ),
    m(
        "fillet2d",
        "std::geom2",
        Shape2,
        &[
            Param::req("shape", Shape2, 0),
            Param::req("r", Length, 1),
            Param::named("segments", Int, "8"),
        ],
    ),
    m(
        "chamfer2d",
        "std::geom2",
        Shape2,
        &[Param::req("shape", Shape2, 0), Param::req("c", Length, 1)],
    ),
    m(
        "minkowski2d",
        "std::geom2",
        Shape2,
        &[Param::req("a", Shape2, 0), Param::req("b", Shape2, 1)],
    ),
    m(
        "voronoi2d",
        "std::geom2",
        Shape2,
        &[
            Param::req("bounds", Shape2, 0),
            Param::named("points", Any, "(or count/seed)"),
            Param::named("count", Int, "12"),
            Param::named("seed", Int, "1"),
            Param::named("wall", Length, "1.5mm"),
            Param::named("cells", Any, "false"),
        ],
    ),
    m(
        "hatch",
        "std::geom2",
        Shape2,
        &[
            Param::req("shape", Shape2, 0),
            Param::named("spacing", Length, "2mm"),
            Param::named("angle", Angle, "45deg"),
            Param::named("width", Length, "0.8mm"),
            Param::named("cross", Any, "false"),
        ],
    ),
    m(
        "svg_path",
        "std::geom2",
        Any,
        &[
            Param::req("d", Str, 0),
            Param::named("scale", Any, "1"),
            Param::named("flip_y", Any, "true"),
            Param::named("segments", Int, "12"),
        ],
    ),
    m(
        "text2d",
        "std::geom2",
        Shape2,
        &[
            Param::req("text", Str, 0),
            Param::named("size", Length, "10mm"),
            Param::named("stroke", Length, "14% of size"),
            Param::named("spacing", Any, "1.0"),
            Param::named("align", Str, "\"left\""),
        ],
    ),
    m(
        "extrude",
        "std::ops",
        Solid,
        &[
            Param::req("profile", Shape2, 0),
            Param::req("h", Length, 1),
            Param::named("twist", Angle, "0deg"),
            Param::named("scale", Any, "1"),
        ],
    ),
    m(
        "revolve",
        "std::ops",
        Solid,
        &[
            Param::req("profile", Shape2, 0),
            Param::opt("angle", Angle, 1, "360deg"),
            Param::named("segments", Int, "auto"),
        ],
    ),
    m(
        "project",
        "std::ops",
        Shape2,
        &[
            Param::req("s", Solid, 0),
            Param::opt("plane", Frame, 1, "world"),
        ],
    ),
    m(
        "trim",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::opt("plane", Frame, 1, "none"),
            Param::opt("keep", Str, 2, "\"above\""),
            Param::named("normal", Vec3, "none"),
            Param::named("offset", Length, "0mm"),
        ],
    ),
    // std::features
    m(
        "hole",
        "std::features",
        Solid,
        &[
            Param::req("d", Any, 0),
            Param::req("depth", Length, 1),
            Param::named("fit", Any, "0"),
            Param::named("comp", Bool, "true"),
        ],
    ),
    m(
        "slot",
        "std::features",
        Solid,
        &[
            Param::req("w", Any, 0),
            Param::req("l", Length, 1),
            Param::req("depth", Length, 2),
            Param::named("fit", Any, "0"),
            Param::named("comp", Bool, "true"),
        ],
    ),
    m(
        "pocket",
        "std::features",
        Solid,
        &[Param::req("size", Any, 0), Param::req("depth", Length, 1)],
    ),
    m(
        "counterbore",
        "std::features",
        Solid,
        &[
            Param::req("d", Any, 0),
            Param::req("depth", Length, 1),
            Param::req("head_d", Length, 2),
            Param::req("head_depth", Length, 3),
            Param::named("fit", Any, "0"),
            Param::named("comp", Bool, "true"),
        ],
    ),
    m(
        "countersink",
        "std::features",
        Solid,
        &[
            Param::req("d", Any, 0),
            Param::req("depth", Length, 1),
            Param::req("head_d", Length, 2),
            Param::opt("angle", Angle, 3, "90deg"),
            Param::named("fit", Any, "0"),
            Param::named("comp", Bool, "true"),
        ],
    ),
    m(
        "drill",
        "std::features",
        Solid,
        &[
            Param::req("target", Solid, 0),
            Param::req("at", Any, 1),
            Param::req("d", Any, 2),
            Param::opt("depth", Any, 3, "\"through\""),
            Param::named("fit", Any, "0"),
            Param::named("comp", Bool, "true"),
        ],
    ),
    m(
        "hole_at",
        "std::features",
        Solid,
        &[
            Param::req("target", Solid, 0),
            Param::opt("size", Str, 1, "\"\""),
            Param::named("at", Any, "(center of the top face)"),
            Param::named("d", Length, "0mm"),
            Param::named("depth", Length, "0mm"),
            Param::named("head", Str, "\"none\""),
            Param::named("insert", Bool, "false"),
            Param::named("clearance", Str, "\"normal\""),
            Param::named("fit", Any, "0"),
            Param::named("comp", Bool, "true"),
        ],
    ),
    m(
        "cut_at",
        "std::features",
        Solid,
        &[
            Param::req("target", Solid, 0),
            Param::req("cutter", Solid, 1),
            Param::req("at", Any, 2),
        ],
    ),
    m(
        "standoff",
        "std::features",
        Solid,
        &[
            Param::req("h", Length, 0),
            Param::req("d", Length, 1),
            Param::opt("hole_d", Length, 2, "0mm"),
            Param::opt("hole_depth", Length, 3, "h"),
            Param::named("fit", Any, "0"),
        ],
    ),
    m(
        "rib",
        "std::features",
        Solid,
        &[
            Param::req("length", Length, 0),
            Param::req("height", Length, 1),
            Param::req("thickness", Length, 2),
            Param::opt("taper", Length, 3, "0mm"),
        ],
    ),
    m(
        "rounded_box",
        "std::features",
        Solid,
        &[
            Param::req("size", Any, 0),
            Param::req("r", Length, 1),
            Param::opt("align", Str, 2, "\"bottom\""),
            Param::named("segments", Int, "auto"),
        ],
    ),
    m(
        "chamfer_box",
        "std::features",
        Solid,
        &[
            Param::req("size", Any, 0),
            Param::req("c", Length, 1),
            Param::opt("align", Str, 2, "\"bottom\""),
        ],
    ),
    m(
        "hollow",
        "std::features",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("wall", Length, 1),
            Param::opt("open", Str, 2, "\"none\""),
            Param::named("method", Str, "\"bbox\""),
            Param::named("quality", Str, "\"normal\""),
            Param::named("cell", Length, "(from quality)"),
        ],
    ),
    m(
        "separate_components",
        "std::features",
        List,
        &[Param::req("s", Solid, 0)],
    ),
    m(
        "fill_hole",
        "std::features",
        Solid,
        &[Param::req("s", Solid, 0)],
    ),
    m("cap", "std::features", Solid, &[Param::req("s", Solid, 0)]),
    m(
        "repair_mesh",
        "std::features",
        Solid,
        &[Param::req("s", Solid, 0)],
    ),
    m(
        "bridge",
        "std::features",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("face_a", Any, 1),
            Param::req("face_b", Any, 2),
            Param::named("r", Length, "2.5mm"),
            Param::named("steps", Int, "8"),
            Param::named("segments", Int, "20"),
        ],
    ),
    m(
        "wrap",
        "std::features",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::named("offset", Length, "0mm"),
            Param::named("quality", Str, "\"normal\""),
            Param::named("cell", Length, "(from quality)"),
        ],
    ),
    m(
        "minkowski",
        "std::features",
        Solid,
        &[
            Param::req("a", Solid, 0),
            Param::req("b", Solid, 1),
            Param::named("quality", Str, "\"normal\""),
            Param::named("cell", Length, "(from quality)"),
        ],
    ),
    // colore (M-40)
    m(
        "rgb",
        "std::ops",
        Kind::Color,
        &[
            Param::req("r", Int, 0),
            Param::req("g", Int, 1),
            Param::req("b", Int, 2),
            Param::opt("a", Int, 3, "255"),
        ],
    ),
    m("hex", "std::ops", Kind::Color, &[Param::req("s", Str, 0)]),
    m(
        "paint",
        "std::ops",
        Solid,
        &[
            Param::req("s", Kind::Any, 0),
            Param::req("color", Kind::Color, 1),
        ],
    ),
    m(
        "material",
        "std::ops",
        Solid,
        &[
            Param::req("s", Kind::Any, 0),
            Param::req("color", Kind::Color, 1),
            Param::named("name", Str, "\"\""),
        ],
    ),
    m(
        "oklch",
        "std::ops",
        Kind::Color,
        &[
            Param::req("l", Num, 0),
            Param::req("c", Num, 1),
            Param::req("h", Angle, 2),
            Param::opt("a", Int, 3, "255"),
        ],
    ),
    m(
        "mix",
        "std::ops",
        Kind::Color,
        &[
            Param::req("a", Kind::Color, 0),
            Param::req("b", Kind::Color, 1),
            Param::req("t", Num, 2),
            Param::named("space", Str, "\"srgb\""),
        ],
    ),
    m(
        "palette",
        "std::ops",
        Kind::List,
        &[Param::req("colors", Kind::List, 0)],
    ),
    // selettori di spigoli, smusso (M-44)
    m(
        "edges",
        "std::ops",
        Kind::Field,
        &[
            Param::req("s", Solid, 0),
            Param::named("angle", Angle, "30deg"),
            Param::named("dir", Str, "\"any\""),
            Param::named("kind", Str, "\"any\""),
            Param::named("r", Length, "1mm"),
            Param::named("above", Length, "(none)"),
            Param::named("below", Length, "(none)"),
            Param::named("pos_axis", Str, "\"z\""),
            Param::named("within_min", Vec3, "(none)"),
            Param::named("within_max", Vec3, "(none)"),
        ],
    ),
    m(
        "faces",
        "std::ops",
        Kind::Field,
        &[
            Param::req("s", Solid, 0),
            Param::named("dir", Str, "\"z\""),
            Param::named("angle", Angle, "30deg"),
            Param::named("r", Length, "1mm"),
        ],
    ),
    m(
        "variable_fillet",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("r_start", Length, 1),
            Param::req("r_end", Length, 2),
            Param::named("from", Length, "(required: where the ramp starts)"),
            Param::named("to", Length, "(required: where the ramp ends)"),
            Param::named("axis", Str, "\"z\""),
            Param::named("edges", Kind::Field, "(all)"),
            Param::named("quality", Str, "\"normal\""),
            Param::named("cell", Length, "(from quality)"),
        ],
    ),
    m(
        "patch",
        "std::ops",
        Solid,
        &[
            Param::req("source", List, 0),
            Param::named("thickness", Length, "1mm"),
            Param::named("u_steps", Int, "16"),
            Param::named("v_steps", Int, "16"),
        ],
    ),
    m(
        "thread",
        "std::ops",
        Solid,
        &[
            Param::req("d", Length, 0),
            Param::named("pitch", Length, "1.5mm"),
            Param::named("length", Length, "10mm"),
            Param::named("depth", Length, "0.541 * pitch"),
            Param::named("internal", Any, "false (true = internal thread cutter)"),
            Param::named("lead_in", Length, "0.5 * pitch"),
            Param::named("segments", Int, "32"),
        ],
    ),
    m(
        "panel_cut",
        "std::ops",
        Any,
        &[
            Param::req("target", Any, 0),
            Param::req("path", Any, 1),
            Param::named("width", Length, "1mm"),
            Param::named("depth", Length, "0.6mm"),
            Param::named("bevel", Length, "0.3mm"),
            Param::named("quality", Str, "\"normal\""),
            Param::named("cell", Length, "(from quality)"),
        ],
    ),
    m(
        "groove_along",
        "std::ops",
        Any,
        &[
            Param::req("target", Any, 0),
            Param::req("path", Any, 1),
            Param::named("width", Length, "1mm"),
            Param::named("depth", Length, "0.6mm"),
            Param::named("bevel", Length, "0.3mm"),
            Param::named("quality", Str, "\"normal\""),
            Param::named("cell", Length, "(from quality)"),
        ],
    ),
    m(
        "emboss",
        "std::ops",
        Any,
        &[
            Param::req("target", Any, 0),
            Param::req("shape", Shape2, 1),
            Param::named("frame", Frame, "world frame"),
            Param::named("depth", Length, "0.8mm"),
            Param::named("quality", Str, "\"normal\""),
            Param::named("cell", Length, "(from quality)"),
        ],
    ),
    m(
        "engrave",
        "std::ops",
        Any,
        &[
            Param::req("target", Any, 0),
            Param::req("shape", Shape2, 1),
            Param::named("frame", Frame, "world frame"),
            Param::named("depth", Length, "0.8mm"),
            Param::named("quality", Str, "\"normal\""),
            Param::named("cell", Length, "(from quality)"),
        ],
    ),
    m(
        "heightmap",
        "std::ops",
        Solid,
        &[
            Param::req("source", Any, 0),
            Param::named("width", Length, "20mm"),
            Param::named("height", Length, "auto (aspect ratio)"),
            Param::named("depth", Length, "3mm"),
            Param::named("base", Length, "1.5mm"),
            Param::named("invert", Any, "false"),
        ],
    ),
    m(
        "stamp",
        "std::ops",
        Any,
        &[
            Param::req("target", Any, 0),
            Param::req("source", Any, 1),
            Param::named("frame", Frame, "world frame"),
            Param::named("width", Length, "10mm"),
            Param::named("height", Length, "auto (aspect ratio)"),
            Param::named("depth", Length, "0.8mm"),
            Param::named("tiling", Any, "false"),
            Param::named("invert", Any, "false"),
            Param::named("quality", Str, "\"normal\""),
            Param::named("cell", Length, "(from quality)"),
        ],
    ),
    m(
        "chamfer",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("c", Length, 1),
            Param::named("edges", Kind::Field, "(all)"),
            Param::named("faces", Kind::Field, "(none)"),
            Param::named("quality", Str, "\"normal\""),
            Param::named("cell", Length, "(from quality)"),
        ],
    ),
    // campi (SDF)
    m(
        "field_sphere",
        "std::ops",
        Kind::Field,
        &[
            Param::opt("d", Length, 0, "(or r)"),
            Param::named("r", Length, "(or d)"),
        ],
    ),
    m(
        "field_box",
        "std::ops",
        Kind::Field,
        &[
            Param::req("size", Any, 0),
            Param::named("round", Length, "0mm"),
        ],
    ),
    m(
        "field_cylinder",
        "std::ops",
        Kind::Field,
        &[
            Param::req("h", Length, 0),
            Param::opt("d", Length, 1, "(or r)"),
            Param::named("r", Length, "(or d)"),
            Param::named("axis", Str, "\"z\""),
        ],
    ),
    m(
        "field_torus",
        "std::ops",
        Kind::Field,
        &[
            Param::req("major", Length, 0),
            Param::req("minor", Length, 1),
            Param::named("axis", Str, "\"z\""),
        ],
    ),
    m(
        "field_capsule",
        "std::ops",
        Kind::Field,
        &[
            Param::req("a", Any, 0),
            Param::req("b", Any, 1),
            Param::opt("d", Length, 2, "(or r)"),
            Param::named("r", Length, "(or d)"),
        ],
    ),
    m(
        "field_plane",
        "std::ops",
        Kind::Field,
        &[
            Param::req("normal", Any, 0),
            Param::named("offset", Length, "0mm"),
        ],
    ),
    m(
        "field_noise",
        "std::ops",
        Kind::Field,
        &[
            Param::req("scale", Length, 0),
            Param::req("seed", Int, 1),
            Param::named("amp", Length, "1mm"),
            Param::named("bias", Length, "0mm"),
        ],
    ),
    m(
        "field_worley",
        "std::ops",
        Kind::Field,
        &[
            Param::req("scale", Length, 0),
            Param::req("seed", Int, 1),
            Param::req("r", Length, 2),
        ],
    ),
    m(
        "twist",
        "std::ops",
        Kind::Solid,
        &[
            Param::req("s", Kind::Solid, 0),
            Param::req("angle", Kind::Angle, 1),
            Param::opt("over", Kind::Length, 2, "(extent along axis)"),
            Param::named("axis", Kind::Str, "\"z\""),
            Param::named("center", Kind::Any, "(origin)"),
            Param::named("quality", Kind::Str, "\"normal\""),
            Param::named("cell", Kind::Length, "(from quality)"),
        ],
    ),
    m(
        "taper",
        "std::ops",
        Kind::Solid,
        &[
            Param::req("s", Kind::Solid, 0),
            Param::req("scale_end", Kind::Any, 1),
            Param::opt("over", Kind::Length, 2, "(extent along axis)"),
            Param::named("axis", Kind::Str, "\"z\""),
            Param::named("center", Kind::Any, "(origin)"),
            Param::named("quality", Kind::Str, "\"normal\""),
            Param::named("cell", Kind::Length, "(from quality)"),
        ],
    ),
    m(
        "bend",
        "std::ops",
        Kind::Solid,
        &[
            Param::req("s", Kind::Solid, 0),
            Param::req("angle", Kind::Angle, 1),
            Param::opt("over", Kind::Length, 2, "(extent along axis)"),
            Param::named("axis", Kind::Str, "\"z\""),
            Param::named("toward", Kind::Str, "\"x\" (\"y\" if axis is x)"),
            Param::named("center", Kind::Any, "(origin)"),
            Param::named("quality", Kind::Str, "\"normal\""),
            Param::named("cell", Kind::Length, "(from quality)"),
        ],
    ),
    m(
        "draft",
        "std::ops",
        Kind::Solid,
        &[
            Param::req("s", Kind::Solid, 0),
            Param::req("angle", Kind::Angle, 1),
            Param::named("axis", Kind::Str, "\"z\""),
            Param::named("pivot", Kind::Length, "(lowest point along axis)"),
            Param::named("quality", Kind::Str, "\"normal\""),
            Param::named("cell", Kind::Length, "(from quality)"),
        ],
    ),
    m(
        "shear",
        "std::ops",
        Kind::Solid,
        &[
            Param::req("s", Kind::Solid, 0),
            Param::req("angle", Kind::Angle, 1),
            Param::named("axis", Kind::Str, "\"z\""),
            Param::named("along", Kind::Str, "\"x\" (\"y\" if axis is x)"),
            Param::named("center", Kind::Any, "(origin)"),
            Param::named("quality", Kind::Str, "\"normal\""),
            Param::named("cell", Kind::Length, "(from quality)"),
        ],
    ),
    m(
        "wave",
        "std::ops",
        Kind::Solid,
        &[
            Param::req("s", Kind::Solid, 0),
            Param::req("amp", Kind::Length, 1),
            Param::req("period", Kind::Length, 2),
            Param::named("axis", Kind::Str, "\"z\""),
            Param::named("along", Kind::Str, "\"x\" (\"y\" if axis is x)"),
            Param::named("center", Kind::Any, "(origin)"),
            Param::named("quality", Kind::Str, "\"normal\""),
            Param::named("cell", Kind::Length, "(from quality)"),
        ],
    ),
    m(
        "smooth_intersection",
        "std::ops",
        Kind::Field,
        &[
            Param::req("a", Kind::Field, 0),
            Param::req("b", Kind::Field, 1),
            Param::req("k", Length, 2),
        ],
    ),
    m(
        "smooth_difference",
        "std::ops",
        Kind::Field,
        &[
            Param::req("a", Kind::Field, 0),
            Param::req("b", Kind::Field, 1),
            Param::req("k", Length, 2),
        ],
    ),
    m(
        "smooth_union",
        "std::ops",
        Kind::Field,
        &[
            Param::req("a", Kind::Field, 0),
            Param::req("b", Kind::Field, 1),
            Param::req("k", Length, 2),
        ],
    ),
    m(
        "field_cone",
        "std::ops",
        Kind::Field,
        &[
            Param::req("a", Any, 0),
            Param::req("b", Any, 1),
            Param::req("r1", Length, 2),
            Param::req("r2", Length, 3),
        ],
    ),
    m(
        "field_tube",
        "std::ops",
        Kind::Field,
        &[
            Param::req("path", Any, 0),
            Param::named("radii", Any, "(one radius per path point)"),
            Param::named("r", Length, "(with r_end, or alone)"),
            Param::named("r_end", Length, "(= r)"),
            Param::named("rx", Length, "(elliptical x semi-axis, requires ry)"),
            Param::named("ry", Length, "(elliptical y semi-axis, requires rx)"),
            Param::named("rx_end", Length, "(= rx)"),
            Param::named("ry_end", Length, "(= ry)"),
            Param::named("k", Length, "5% of the smallest radius"),
        ],
    ),
    m(
        "path_pattern",
        "std::ops",
        Kind::Field,
        &[
            Param::req("f", Any, 0),
            Param::req("path", Any, 1),
            Param::opt("count", Int, 2, "auto (from step)"),
            Param::named("step", Length, "none (arc-length step)"),
            Param::named("align", Any, "false (true = +z follows the tangent)"),
            Param::named("up", Vec3, "auto"),
            Param::named("scale_range", Any, "[1, 1]"),
            Param::named("jitter", Any, "0mm"),
            Param::named("seed", Int, "0"),
            Param::named("k", Length, "0.01mm"),
        ],
    ),
    m(
        "instances",
        "std::ops",
        Solid,
        &[
            Param::req("target", Solid, 0),
            Param::req("frames", List, 1),
            Param::named("k", Length, "0.01mm"),
        ],
    ),
    m(
        "scatter",
        "std::ops",
        Kind::Field,
        &[
            Param::req("f", Any, 0),
            Param::req("count", Int, 1),
            Param::req("min", Any, 2),
            Param::req("max", Any, 3),
            Param::req("seed", Int, 4),
            Param::named("yaw", Any, "false (true = random rotation around z)"),
            Param::named("k", Length, "0.01mm"),
        ],
    ),
    m(
        "path_length",
        "std::geom2",
        Length,
        &[Param::req("path", Any, 0)],
    ),
    m(
        "point_at",
        "std::geom2",
        Any,
        &[Param::req("path", Any, 0), Param::req("t", Any, 1)],
    ),
    m(
        "tangent_at",
        "std::geom2",
        Any,
        &[Param::req("path", Any, 0), Param::req("t", Any, 1)],
    ),
    m(
        "resample",
        "std::geom2",
        Any,
        &[Param::req("path", Any, 0), Param::req("count", Int, 1)],
    ),
    m(
        "trim_path",
        "std::geom2",
        Any,
        &[
            Param::req("path", Any, 0),
            Param::req("start", Any, 1),
            Param::req("end", Any, 2),
        ],
    ),
    m(
        "split_path",
        "std::geom2",
        Any,
        &[Param::req("path", Any, 0), Param::req("t", Any, 1)],
    ),
    m(
        "metaball",
        "std::ops",
        Kind::Field,
        &[
            Param::req("points", Any, 0),
            Param::named("radii", Any, "(one radius per point)"),
            Param::named("r", Length, "(uniform radius if radii omitted)"),
            Param::named("k", Length, "50% of the smallest radius"),
        ],
    ),
    m(
        "skin_path",
        "std::ops",
        Kind::Field,
        &[
            Param::req("paths", Any, 0),
            Param::named("r", Length, "2mm"),
            Param::named("k", Length, "35% of r"),
        ],
    ),
    m(
        "field_skeleton",
        "std::ops",
        Kind::Field,
        &[
            Param::req("nodes", Any, 0),
            Param::req("radii", Any, 1),
            Param::req("edges", Any, 2),
            Param::named("k", Length, "35% of the smallest radius"),
        ],
    ),
    m(
        "curve_deform",
        "std::ops",
        Kind::Field,
        &[
            Param::req("f", Kind::Field, 0),
            Param::req("path", Any, 1),
            Param::named("axis", Any, "\"z\""),
            Param::named("up", Any, "[0, 0, 1]"),
        ],
    ),
    m(
        "field_ellipsoid",
        "std::ops",
        Kind::Field,
        &[Param::req("radii", Kind::Any, 0)],
    ),
    m(
        "paint_where",
        "std::ops",
        Solid,
        &[
            Param::req("s", Any, 0),
            Param::req("region", Kind::Field, 1),
            Param::req("color", Kind::Color, 2),
        ],
    ),
    m(
        "gradient",
        "std::ops",
        Solid,
        &[
            Param::req("target", Any, 0),
            Param::named_req("from", Kind::Color),
            Param::named_req("to", Kind::Color),
            Param::named("axis", Str, "\"z\""),
            Param::named("p0", Vec3, "(none)"),
            Param::named("p1", Vec3, "(none)"),
        ],
    ),
    m(
        "paint_by_normal",
        "std::ops",
        Solid,
        &[
            Param::req("target", Any, 0),
            Param::named_req("dir", Vec3),
            Param::named_req("color", Kind::Color),
            Param::named("angle", Angle, "45deg"),
        ],
    ),
    m(
        "paint_cavity",
        "std::ops",
        Solid,
        &[
            Param::req("target", Any, 0),
            Param::named_req("color", Kind::Color),
            Param::named("threshold", Num, "0.08"),
        ],
    ),
    m(
        "paint_curvature",
        "std::ops",
        Solid,
        &[
            Param::req("target", Any, 0),
            Param::named_req("color", Kind::Color),
            Param::named("convex", Bool, "true"),
            Param::named("threshold", Num, "0.08"),
        ],
    ),
    m(
        "paint_noise",
        "std::ops",
        Solid,
        &[
            Param::req("target", Any, 0),
            Param::named_req("scale", Length),
            Param::named_req("seed", Int),
            Param::named_req("from", Kind::Color),
            Param::named_req("to", Kind::Color),
        ],
    ),
    m(
        "paint_worley",
        "std::ops",
        Solid,
        &[
            Param::req("target", Any, 0),
            Param::named_req("scale", Length),
            Param::named_req("seed", Int),
            Param::named_req("from", Kind::Color),
            Param::named_req("to", Kind::Color),
        ],
    ),
    m(
        "clip",
        "std::ops",
        Kind::Field,
        &[
            Param::req("target", Kind::Field, 0),
            Param::named_req("normal", Vec3),
            Param::named("offset", Length, "0mm"),
            Param::named("keep", Str, "\"below\""),
        ],
    ),
    m(
        "cut_plane",
        "std::ops",
        Kind::Field,
        &[
            Param::req("target", Kind::Field, 0),
            Param::named_req("normal", Vec3),
            Param::named("offset", Length, "0mm"),
            Param::named("keep", Str, "\"below\""),
        ],
    ),
    m(
        "inflate",
        "std::ops",
        Kind::Field,
        &[
            Param::req("target", Kind::Field, 0),
            Param::req("mask", Kind::Field, 1),
            Param::req("amount", Length, 2),
            Param::named("falloff", Length, "2mm"),
        ],
    ),
    m(
        "crease",
        "std::ops",
        Kind::Field,
        &[
            Param::req("target", Kind::Field, 0),
            Param::req("mask", Kind::Field, 1),
            Param::req("depth", Length, 2),
            Param::named("width", Length, "2mm"),
        ],
    ),
    m(
        "pinch",
        "std::ops",
        Kind::Field,
        &[
            Param::req("target", Kind::Field, 0),
            Param::req("mask", Kind::Field, 1),
            Param::req("depth", Length, 2),
            Param::named("width", Length, "2mm"),
        ],
    ),
    m(
        "paint_decal",
        "std::ops",
        Solid,
        &[
            Param::req("target", Any, 0),
            Param::req("shape", Shape2, 1),
            Param::req("frame", Frame, 2),
            Param::named_req("color", Kind::Color),
            Param::named("depth", Length, "2mm"),
        ],
    ),
    m(
        "field_from_solid",
        "std::ops",
        Kind::Field,
        &[Param::req("s", Solid, 0)],
    ),
    m(
        "field_to_solid",
        "std::ops",
        Solid,
        &[
            Param::req("f", Kind::Field, 0),
            Param::named("quality", Str, "\"normal\""),
            Param::named("cell", Length, "(from quality)"),
            Param::named("detail", List, "[]"),
            Param::named("adaptive_curvature", Bool, "false"),
        ],
    ),
    m(
        "blend",
        "std::ops",
        Solid,
        &[
            Param::req("a", Solid, 0),
            Param::req("b", Solid, 1),
            Param::req("r", Length, 2),
            Param::named("quality", Str, "\"normal\""),
            Param::named("cell", Length, "(from quality)"),
        ],
    ),
    m(
        "grow",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("by", Length, 1),
            Param::named("quality", Str, "\"normal\""),
            Param::named("cell", Length, "(from quality)"),
        ],
    ),
    m(
        "refine",
        "std::ops",
        Solid,
        &[Param::req("s", Solid, 0), Param::req("max_edge", Length, 1)],
    ),
    m(
        "smooth",
        "std::ops",
        Kind::Solid,
        &[
            Param::req("s", Kind::Solid, 0),
            Param::named("iterations", Kind::Int, "10"),
            Param::named("lambda", Kind::Any, "0.5"),
            Param::named("method", Kind::Str, "\"taubin\""),
            Param::named("preserve_edges", Kind::Bool, "false"),
            Param::named("angle", Kind::Angle, "30deg"),
        ],
    ),
    m(
        "simplify",
        "std::ops",
        Kind::Solid,
        &[
            Param::req("s", Kind::Solid, 0),
            Param::req("tolerance", Kind::Length, 1),
        ],
    ),
    m(
        "remesh",
        "std::ops",
        Kind::Solid,
        &[
            Param::req("s", Kind::Solid, 0),
            Param::named("quality", Kind::Str, "\"normal\""),
            Param::named("cell", Kind::Length, "(from quality)"),
        ],
    ),
    m(
        "shrink",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("by", Length, 1),
            Param::named("quality", Str, "\"normal\""),
            Param::named("cell", Length, "(from quality)"),
        ],
    ),
    m(
        "thicken",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("t", Length, 1),
            Param::named("side", Str, "\"outer\""),
            Param::named("quality", Str, "\"normal\""),
            Param::named("cell", Length, "(from quality)"),
        ],
    ),
    m(
        "fillet",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("r", Length, 1),
            Param::named("kind", Str, "\"convex\""),
            Param::named("edges", Kind::Field, "(all)"),
            Param::named("faces", Kind::Field, "(none)"),
            Param::named("quality", Str, "\"normal\""),
            Param::named("cell", Length, "(from quality)"),
        ],
    ),
    m(
        "lattice",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("period", Length, 1),
            Param::req("thickness", Length, 2),
            Param::named("kind", Str, "\"gyroid\""),
            Param::named("thickness_end", Length, "(= thickness)"),
            Param::named("grade_axis", Str, "\"z\""),
            Param::named("grade_from", Length, "(with thickness_end)"),
            Param::named("grade_to", Length, "(with thickness_end)"),
            Param::named("quality", Str, "\"normal\""),
            Param::named("cell", Length, "(from quality)"),
        ],
    ),
    m(
        "displace",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("amp", Length, 1),
            Param::req("scale", Length, 2),
            Param::req("seed", Int, 3),
            Param::named("quality", Str, "\"normal\""),
            Param::named("cell", Length, "(from quality)"),
        ],
    ),
    // std::pattern
    m(
        "linear_pattern",
        "std::pattern",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("count", Int, 1),
            Param::req("step", Vec3, 2),
        ],
    ),
    m(
        "grid_pattern",
        "std::pattern",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("nx", Int, 1),
            Param::req("ny", Int, 2),
            Param::req("dx", Length, 3),
            Param::req("dy", Length, 4),
            Param::opt("align", Str, 5, "\"corner\""),
        ],
    ),
    m(
        "hex_pattern",
        "std::pattern",
        Any,
        &[
            Param::req("target", Any, 0),
            Param::req("nx", Int, 1),
            Param::req("ny", Int, 2),
            Param::req("spacing", Length, 3),
            Param::named("align", Str, "\"corner\""),
            Param::named("k", Length, "0.01mm"),
        ],
    ),
    m(
        "spherical_pattern",
        "std::pattern",
        Any,
        &[
            Param::req("target", Any, 0),
            Param::req("count", Int, 1),
            Param::named("r", Length, "10mm"),
            Param::named("align_normal", Any, "true"),
            Param::named("k", Length, "0.01mm"),
        ],
    ),
    m(
        "scatter_surface",
        "std::pattern",
        List,
        &[
            Param::req("target", Any, 0),
            Param::req("count", Int, 1),
            Param::named("seed", Int, "1"),
            Param::named("align_normal", Any, "true"),
            Param::named("min_dist", Length, "0mm"),
        ],
    ),
    m(
        "surface_pattern",
        "std::pattern",
        Any,
        &[
            Param::req("target", Any, 0),
            Param::req("item", Any, 1),
            Param::req("count", Int, 2),
            Param::named("seed", Int, "1"),
            Param::named("align_normal", Any, "true"),
            Param::named("min_dist", Length, "0mm"),
            Param::named("k", Length, "0.01mm"),
        ],
    ),
    m(
        "polar_pattern",
        "std::pattern",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("count", Int, 1),
            Param::opt("angle", Angle, 2, "360deg"),
            Param::opt("axis", Any, 3, "z"),
        ],
    ),
    // std::measure
    m(
        "volume",
        "std::measure",
        Kind::Volume,
        &[Param::req("s", Solid, 0)],
    ),
    m(
        "area",
        "std::measure",
        Kind::Area,
        &[Param::req("s", Solid, 0)],
    ),
    m(
        "mass",
        "std::measure",
        Kind::Mass,
        &[Param::req("s", Solid, 0)],
    ),
    m(
        "center_of_mass",
        "std::measure",
        Vec3,
        &[Param::req("s", Solid, 0)],
    ),
    m(
        "min_distance",
        "std::measure",
        Any,
        &[Param::req("a", Solid, 0), Param::req("b", Solid, 1)],
    ),
    m(
        "overlap_volume",
        "std::measure",
        Any,
        &[Param::req("a", Solid, 0), Param::req("b", Solid, 1)],
    ),
    m(
        "no_overlap",
        "std::measure",
        Bool,
        &[Param::req("a", Solid, 0), Param::req("b", Solid, 1)],
    ),
    m(
        "contains",
        "std::measure",
        Any,
        &[Param::req("outer", Solid, 0), Param::req("inner", Any, 1)],
    ),
    m(
        "component_count",
        "std::measure",
        Int,
        &[Param::req("s", Solid, 0)],
    ),
    // std::tolerance
    m(
        "tol",
        "std::tolerance",
        Any,
        &[
            Param::req("nominal", Length, 0),
            Param::opt("plus", Length, 1, "0mm"),
            Param::opt("minus", Length, 2, "0mm"),
            Param::named("pm", Length, "none"),
        ],
    ),
    m(
        "fit_gap",
        "std::tolerance",
        Length,
        &[Param::req("kind", Str, 0)],
    ),
    m("hole_comp", "std::tolerance", Length, &[]),
    m("process_capability", "std::tolerance", Length, &[]),
    m(
        "in_tol",
        "std::tolerance",
        Bool,
        &[Param::req("value", Length, 0), Param::req("d", Any, 1)],
    ),
    m(
        "target",
        "std::tolerance",
        Length,
        &[Param::req("d", Any, 0)],
    ),
    // std::fasteners
    m(
        "fastener",
        "std::fasteners",
        Record,
        &[Param::req("size", Str, 0)],
    ),
    m(
        "screw_hole",
        "std::fasteners",
        Solid,
        &[
            Param::req("size", Str, 0),
            Param::req("depth", Length, 1),
            Param::named("clearance", Str, "\"normal\""),
            Param::named("head", Str, "\"none\""),
        ],
    ),
    m(
        "nut_trap",
        "std::fasteners",
        Solid,
        &[
            Param::req("size", Str, 0),
            Param::opt("depth", Length, 1, "nut height + 0.4mm"),
            Param::named("fit", Any, "0"),
            Param::named("comp", Bool, "true"),
        ],
    ),
    m(
        "heat_insert_hole",
        "std::fasteners",
        Solid,
        &[
            Param::req("size", Str, 0),
            Param::opt("depth", Length, 1, "insert depth + 1mm"),
            Param::named("fit", Any, "0"),
            Param::named("comp", Bool, "true"),
        ],
    ),
    // std::enclosure
    m(
        "box_with_lid",
        "std::enclosure",
        Kind::Record,
        &[
            Param::req("inner", Vec3, 0),
            Param::opt("wall", Length, 1, "2.4mm"),
            Param::named("lid_t", Length, "wall"),
            Param::named("lip_h", Length, "3mm"),
            Param::named("screw", Str, "\"M3\""),
            Param::named("insert", Kind::Bool, "false"),
        ],
    ),
    // std::spatial (M-50)
    m(
        "closest_point",
        "std::spatial",
        Kind::Record,
        &[Param::req("target", Any, 0), Param::req("p", Vec3, 1)],
    ),
    m(
        "distance_between",
        "std::spatial",
        Length,
        &[Param::req("a", Any, 0), Param::req("b", Any, 1)],
    ),
    m(
        "intersects",
        "std::spatial",
        Bool,
        &[Param::req("a", Any, 0), Param::req("b", Any, 1)],
    ),
    m(
        "ray_cast",
        "std::spatial",
        Kind::Record,
        &[
            Param::req("target", Any, 0),
            Param::req("origin", Vec3, 1),
            Param::req("dir", Vec3, 2),
        ],
    ),
    m(
        "section_area",
        "std::spatial",
        Kind::Area,
        &[Param::req("s", Solid, 0), Param::req("z", Length, 1)],
    ),
    m(
        "min_wall",
        "std::spatial",
        Length,
        &[Param::req("s", Solid, 0)],
    ),
    m(
        "project_path",
        "std::spatial",
        Any,
        &[
            Param::req("target", Any, 0),
            Param::req("path2", Any, 1),
            Param::req("frame", Frame, 2),
        ],
    ),
    m(
        "inertia_tensor",
        "std::spatial",
        Kind::Record,
        &[
            Param::req("s", Solid, 0),
            Param::named("density", Num, "1.0"),
        ],
    ),
    m(
        "balance_check",
        "std::spatial",
        Kind::Record,
        &[
            Param::req("s", Solid, 0),
            Param::named("support_plane", Length, "bbox(s).min.z"),
        ],
    ),
    // std::ops: FFD, warp da funzione e posa a scheletro (M-32)
    m(
        "ffd",
        "std::ops",
        Kind::Solid,
        &[
            Param::req("s", Kind::Solid, 0),
            Param::req("grid", Kind::List, 1),
            Param::named("bounds", Kind::Any, "(bbox of s)"),
            Param::named("quality", Kind::Str, "\"normal\""),
            Param::named("cell", Kind::Length, "(from quality)"),
        ],
    ),
    m(
        "warp",
        "std::ops",
        Kind::Solid,
        &[
            Param::req("s", Kind::Solid, 0),
            Param::req("f", Kind::Any, 1),
            Param::named("grid", Kind::Any, "[5, 5, 5]"),
            Param::named("bounds", Kind::Any, "(bbox of s)"),
            Param::named("quality", Kind::Str, "\"normal\""),
            Param::named("cell", Kind::Length, "(from quality)"),
        ],
    ),
    m(
        "armature",
        "std::ops",
        Kind::Record,
        &[Param::req("bones", Kind::List, 0)],
    ),
    m(
        "pose",
        "std::ops",
        Kind::Solid,
        &[
            Param::req("s", Kind::Solid, 0),
            Param::req("arm", Kind::Any, 1),
            Param::req("pose", Kind::Any, 2),
            Param::named("falloff", Kind::Length, "(mean bone length)"),
            Param::named("quality", Kind::Str, "\"normal\""),
            Param::named("cell", Kind::Length, "(from quality)"),
        ],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn names_are_unique() {
        let mut seen = BTreeSet::new();
        for sig in REGISTRY {
            assert!(
                seen.insert(sig.name),
                "nome duplicato nel registro: {}",
                sig.name
            );
        }
    }

    #[test]
    fn modules_look_valid() {
        for sig in REGISTRY {
            assert!(
                sig.module.starts_with("std::"),
                "{}: {}",
                sig.name,
                sig.module
            );
        }
    }

    #[test]
    fn migrated_signatures_are_well_formed() {
        for sig in REGISTRY {
            let Some(params) = sig.params else { continue };
            let mut names = BTreeSet::new();
            for p in params {
                assert!(
                    names.insert(p.name),
                    "{}: parametro duplicato {}",
                    sig.name,
                    p.name
                );
            }
            let mut pos: Vec<usize> = params.iter().filter_map(|p| p.pos).collect();
            pos.sort_unstable();
            let expected: Vec<usize> = (0..pos.len()).collect();
            assert_eq!(
                pos, expected,
                "{}: posizioni con buchi o duplicati",
                sig.name
            );
            // fra i posizionali, nessun obbligatorio dopo un opzionale
            let mut positional: Vec<&Param> = params.iter().filter(|p| p.pos.is_some()).collect();
            positional.sort_by_key(|p| p.pos);
            let mut seen_opt = false;
            for p in positional {
                if p.default.is_some() {
                    seen_opt = true;
                } else {
                    assert!(
                        !seen_opt,
                        "{}: `{}` obbligatorio dopo un opzionale",
                        sig.name, p.name
                    );
                }
            }
        }
    }

    #[test]
    fn bind_positional_and_named() {
        let cyl = find("cylinder").unwrap();
        let r = bind_positions(cyl, &[None, None]).unwrap();
        assert_eq!(&r[..2], &[Some(0), Some(1)]);
        let r = bind_positions(cyl, &[Some("h"), Some("r")]).unwrap();
        assert_eq!(r[0], Some(0));
        // un nominato non sposta i posizionali: `box(align: .., size)` = size e' il primo posizionale
        let b = find("box").unwrap();
        let r = bind_positions(b, &[Some("align"), None]).unwrap();
        assert_eq!(&r[..2], &[Some(1), Some(0)]);
    }

    #[test]
    fn bind_errors() {
        let cyl = find("cylinder").unwrap();
        let b = find("box").unwrap();
        assert!(matches!(
            bind_positions(cyl, &[Some("h"), Some("d"), Some("r")]),
            Err(BindError::OneOf { given: 2, .. })
        ));
        assert!(matches!(
            bind_positions(cyl, &[Some("h")]),
            Err(BindError::OneOf { given: 0, .. })
        ));
        assert_eq!(
            bind_positions(b, &[None, Some("alig")]),
            Err(BindError::UnknownName {
                name: "alig".to_string(),
                suggestion: Some("align")
            })
        );
        assert!(matches!(
            bind_positions(b, &[Some("size"), None]),
            Err(BindError::Duplicate { .. })
        ));
        assert_eq!(
            bind_positions(b, &[None, None, None]),
            Err(BindError::TooManyPositional { max: 2, got: 3 })
        );
        assert_eq!(
            bind_positions(b, &[]),
            Err(BindError::Missing { name: "size" })
        );
    }

    #[test]
    fn every_migrated_signature_binds_its_required_params() {
        // ogni firma accetta una chiamata con tutti gli obbligatori passati per nome
        // (le firme con ONE_OF ricevono il primo parametro del gruppo)
        for sig in REGISTRY {
            let params = sig.params.expect("firma migrata");
            let group = one_of(sig.name);
            let names: Vec<Option<&str>> = params
                .iter()
                .filter(|p| {
                    p.default.is_none() || group.is_some_and(|g| g.first() == Some(&p.name))
                })
                .map(|p| Some(p.name))
                .collect();
            bind_positions(sig, &names).unwrap_or_else(|e| panic!("{}: {e}", sig.name));
        }
    }

    #[test]
    fn bind_any_tries_alternatives() {
        for sig in ALT_SIGS {
            assert!(
                find(sig.name).is_some(),
                "ALT_SIGS: `{}` non registrato",
                sig.name
            );
        }
        assert!(bind_any("slice", &[None, None, None]).is_ok());
        assert!(bind_any("slice", &[None, Some("z")]).is_ok());
        assert!(bind_any("slice", &[None, Some("plane")]).is_ok());
        assert!(bind_any("slice", &[None, Some("zz")]).is_err());
        assert!(bind_any("ellipse", &[None, None]).is_ok());
        assert!(bind_any("ellipse", &[None]).is_ok());
        assert_eq!(bind_any("nope", &[None]), Ok(Vec::new()));
    }

    #[test]
    fn d59_lists_reference_real_entries_and_do_not_overlap() {
        for name in INTERNAL.iter().chain(DEPRECATED.iter().map(|d| &d.0)) {
            assert!(find(name).is_some(), "`{name}` non registrato");
        }
        for name in INTERNAL {
            assert!(replacement(name).is_none(), "{name}");
        }
        assert_eq!(visibility("hole_at"), Visibility::Internal);
        assert_eq!(visibility("screw_hole"), Visibility::Deprecated);
        assert_eq!(visibility("fastener"), Visibility::Visible);
    }

    fn visible_count() -> usize {
        REGISTRY
            .iter()
            .filter(|s| visibility(s.name) == Visibility::Visible)
            .count()
    }

    #[test]
    fn visible_count_does_not_grow() {
        assert!(
            visible_count() <= 228,
            "builtin visibili: {}",
            visible_count()
        );
    }

    #[test]
    #[ignore = "US-15 AC-01: oggi 228 visibili; il resto del consolidamento dipende da leve non implementate"]
    fn d21_visible_limit() {
        assert!(
            visible_count() <= 184,
            "builtin visibili: {}",
            visible_count()
        );
    }

    #[test]
    fn find_works() {
        assert_eq!(find("rib").map(|s| s.module), Some("std::features"));
        assert!(find("nope").is_none());
    }

    #[test]
    fn one_of_and_overloads_reference_real_entries() {
        for (name, group) in ONE_OF {
            let sig = find(name).unwrap_or_else(|| panic!("ONE_OF: `{name}` non registrato"));
            let params = sig.params.expect("firma migrata");
            for g in *group {
                assert!(
                    params.iter().any(|p| p.name == *g),
                    "ONE_OF: `{name}` non ha il parametro `{g}`"
                );
            }
        }
        for (name, _) in OVERLOADS {
            assert!(find(name).is_some(), "OVERLOADS: `{name}` non registrato");
        }
        assert_eq!(one_of("cylinder"), Some(&["d", "r"][..]));
        assert_eq!(one_of("box"), None);
    }

    #[test]
    fn migrated_count_does_not_shrink() {
        let n = REGISTRY.iter().filter(|s| s.params.is_some()).count();
        assert!(
            n >= REGISTRY.len(),
            "firme migrate: {n} su {}",
            REGISTRY.len()
        );
    }
}
