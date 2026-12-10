// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Gianluca Cinquegrana

//! Valori runtime, ruoli `body`/`void`, `Frame`, `Dim` e matrici di Sloth v1.2 (§6.5, §6.6, §10.1).

use sloth_ir::{Mat4, NodeId};
use sloth_syntax::ast::{Block, ParamDecl};
use sloth_typeck::SolidRole;
use sloth_units::Dim;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct UserFn {
    pub name: String,
    pub params: Vec<ParamDecl>,
    pub body: Block,
    pub is_part: bool,
    /// Stato locale catturato alla creazione di una lambda (M-61c); `None` per fn e part.
    pub captured: Option<Arc<std::collections::HashMap<Arc<str>, Value>>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PrintOrient {
    AsModeled,
    Up([f64; 3]),
    Auto,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PrintSettings {
    pub orient: PrintOrient,
    pub supports_forbid: Option<bool>,
    pub bodies_single: Option<bool>,
    pub material: Option<String>,
    pub layer: Option<f64>,
    pub min_wall: Option<f64>,
    pub overhang_deg: Option<f64>,
    pub max_bridge: Option<f64>,
    pub max_colors: Option<u32>,
}

impl Default for PrintSettings {
    fn default() -> Self {
        Self {
            orient: PrintOrient::AsModeled,
            supports_forbid: None,
            bodies_single: None,
            material: None,
            layer: None,
            min_wall: None,
            overhang_deg: None,
            max_bridge: None,
            max_colors: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameVal {
    pub origin: [f64; 3],
    pub x: [f64; 3],
    pub y: [f64; 3],
    pub z: [f64; 3],
}

impl FrameVal {
    pub const WORLD: FrameVal = FrameVal {
        origin: [0.0, 0.0, 0.0],
        x: [1.0, 0.0, 0.0],
        y: [0.0, 1.0, 0.0],
        z: [0.0, 0.0, 1.0],
    };

    pub fn from_origin_xz(
        origin: [f64; 3],
        raw_x: [f64; 3],
        raw_z: [f64; 3],
    ) -> Result<Self, &'static str> {
        let z = normalize3(raw_z).ok_or("frame `z` axis cannot be zero")?;
        // Ortogonalizza x rispetto a z: x' = x - (x·z)z
        let dot_xz = dot3(raw_x, z);
        let orth_x = [
            raw_x[0] - dot_xz * z[0],
            raw_x[1] - dot_xz * z[1],
            raw_x[2] - dot_xz * z[2],
        ];
        let x = normalize3(orth_x).ok_or("frame `x` axis cannot be zero or parallel to `z`")?;
        let y = cross3(z, x);
        Ok(Self { origin, x, y, z })
    }

    pub fn shift(&self, v: [f64; 3]) -> Self {
        Self {
            origin: [
                self.origin[0] + v[0] * self.x[0] + v[1] * self.y[0] + v[2] * self.z[0],
                self.origin[1] + v[0] * self.x[1] + v[1] * self.y[1] + v[2] * self.z[1],
                self.origin[2] + v[0] * self.x[2] + v[1] * self.y[2] + v[2] * self.z[2],
            ],
            ..*self
        }
    }

    /// Matrice affine 4x4 che porta le coordinate locali del frame nel mondo (`to_frame`).
    pub fn to_world_mat4(&self) -> Mat4 {
        Mat4([
            self.x[0],
            self.y[0],
            self.z[0],
            self.origin[0],
            self.x[1],
            self.y[1],
            self.z[1],
            self.origin[1],
            self.x[2],
            self.y[2],
            self.z[2],
            self.origin[2],
            0.0,
            0.0,
            0.0,
            1.0,
        ])
    }

    pub fn transform(&self, m: &Mat4) -> Self {
        let origin = transform_point(m, self.origin);
        let x = normalize3(transform_dir(m, self.x)).unwrap_or(self.x);
        let y = normalize3(transform_dir(m, self.y)).unwrap_or(self.y);
        let z = normalize3(transform_dir(m, self.z)).unwrap_or(self.z);
        Self { origin, x, y, z }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DimVal {
    pub nominal: f64,
    pub plus: f64,
    pub minus: f64,
}

impl DimVal {
    pub fn lo(self) -> f64 {
        self.nominal - self.minus
    }

    pub fn hi(self) -> f64 {
        self.nominal + self.plus
    }

    pub fn target(self) -> f64 {
        (self.lo() + self.hi()) * 0.5
    }

    pub fn width(self) -> f64 {
        self.hi() - self.lo()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BBoxVal {
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub size: [f64; 3],
    pub center: [f64; 3],
}

#[derive(Debug, Clone)]
pub struct SolidVal {
    pub node: NodeId,
    pub role: SolidRole,
    pub anchors: BTreeMap<String, FrameVal>,
    pub print: Option<PrintSettings>,
}

impl SolidVal {
    pub fn body(node: NodeId) -> Self {
        Self {
            node,
            role: SolidRole::Body,
            anchors: BTreeMap::new(),
            print: None,
        }
    }

    pub fn void(node: NodeId) -> Self {
        Self {
            node,
            role: SolidRole::Void,
            anchors: BTreeMap::new(),
            print: None,
        }
    }

    pub fn transformed(&self, new_node: NodeId, mat: &Mat4) -> Self {
        let mut anchors = BTreeMap::new();
        for (k, f) in &self.anchors {
            anchors.insert(k.clone(), f.transform(mat));
        }
        Self {
            node: new_node,
            role: self.role,
            anchors,
            print: self.print.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Value {
    Int(i64),
    Num(f64),
    Qty { value: f64, dim: Dim },
    Dim(DimVal),
    Bool(bool),
    Str(String),
    Shape2(NodeId),
    Path(NodeId),
    Field(NodeId),
    Color(u32),
    Solid(SolidVal),
    Frame(FrameVal),
    BBox(BBoxVal),
    Vec2([f64; 2], Dim),
    Vec3([f64; 3], Dim),
    List(Vec<Value>),
    Record(BTreeMap<String, Value>),
    Fn(Arc<UserFn>),
    Builtin(&'static str),
    Unit,
}

impl Value {
    pub fn from_dim(value: f64, dim: Dim) -> Self {
        if dim.is_num() {
            Value::Num(value)
        } else {
            Value::Qty { value, dim }
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Num(n) => Some(*n),
            Value::Qty { value, .. } => Some(*value),
            Value::Dim(d) => Some(d.target()),
            _ => None,
        }
    }

    pub fn as_dim(&self) -> Option<Dim> {
        match self {
            Value::Int(_) | Value::Num(_) => Some(Dim::NUM),
            Value::Qty { dim, .. } => Some(*dim),
            Value::Dim(_) => Some(Dim::LENGTH),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            Value::Num(n) if n.fract() == 0.0 => Some(*n as i64),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn as_shape2(&self) -> Option<NodeId> {
        match self {
            Value::Shape2(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_solid(&self) -> Option<&SolidVal> {
        match self {
            Value::Solid(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_vec2(&self) -> Option<[f64; 2]> {
        match self {
            Value::Vec2(v, _) => Some(*v),
            Value::List(items) if items.len() == 2 => {
                Some([items[0].as_f64()?, items[1].as_f64()?])
            }
            _ => None,
        }
    }

    /// Dimensione di un vettore (`Vec2`/`Vec3`, o lista di 2-3 numeri); `None` negli altri casi.
    pub fn vec_dim(&self) -> Option<Dim> {
        match self {
            Value::Vec2(_, d) | Value::Vec3(_, d) => Some(*d),
            Value::List(items)
                if (items.len() == 2 || items.len() == 3)
                    && items.iter().all(|v| v.as_f64().is_some()) =>
            {
                Some(literal_dim(items))
            }
            _ => None,
        }
    }

    pub fn as_vec3(&self) -> Option<[f64; 3]> {
        match self {
            Value::Vec3(v, _) => Some(*v),
            Value::List(items) if items.len() == 3 => {
                Some([items[0].as_f64()?, items[1].as_f64()?, items[2].as_f64()?])
            }
            _ => None,
        }
    }
}

/// Dimensione di un letterale vettoriale: quella comune degli elementi con dimensione
/// (gli elementi adimensionali, p.es. lo zero, sono tollerati); tutti adimensionali -> `NUM`;
/// dimensioni in conflitto -> `LENGTH` (comportamento storico).
pub fn literal_dim(items: &[Value]) -> Dim {
    let mut found: Option<Dim> = None;
    for it in items {
        let d = it.as_dim().unwrap_or(Dim::NUM);
        if d == Dim::NUM {
            continue;
        }
        match found {
            None => found = Some(d),
            Some(f) if f == d => {}
            Some(_) => return Dim::LENGTH,
        }
    }
    found.unwrap_or(Dim::NUM)
}

fn dim_suffix(d: Dim) -> String {
    if d == Dim::NUM {
        String::new()
    } else if d == Dim::LENGTH {
        "mm".to_string()
    } else {
        format!("<{d}>")
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Int(i) => write!(f, "{i}"),
            Value::Num(n) => write!(f, "{n}"),
            Value::Qty { value, dim } => {
                let unit = match *dim {
                    Dim::LENGTH => "mm",
                    Dim::AREA => "mm2",
                    Dim::VOLUME => "mm3",
                    Dim::ANGLE => "deg",
                    Dim::MASS => "g",
                    _ => "",
                };
                if *dim == Dim::ANGLE {
                    write!(f, "{}{unit}", value.to_degrees())
                } else if unit.is_empty() {
                    write!(f, "{value}")
                } else {
                    write!(f, "{value}{unit}")
                }
            }
            Value::Dim(d) => write!(f, "tol({}mm, +{}mm, -{}mm)", d.nominal, d.plus, d.minus),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Str(s) => write!(f, "{s}"),
            Value::Shape2(n) => write!(f, "Shape2(#{})", n.0),
            Value::Path(n) => write!(f, "Path(#{})", n.0),
            Value::Field(n) => write!(f, "Field(#{})", n.0),
            Value::Color(c) => {
                if c & 0xFF == 0xFF {
                    write!(f, "#{:06X}", c >> 8)
                } else {
                    write!(f, "#{c:08X}")
                }
            }
            Value::Solid(s) => write!(f, "Solid(#{}, {:?})", s.node.0, s.role),
            Value::Frame(fr) => write!(f, "Frame({:?})", fr.origin),
            Value::BBox(b) => write!(
                f,
                "BBox(size: [{:.3}mm, {:.3}mm, {:.3}mm])",
                b.size[0], b.size[1], b.size[2]
            ),
            Value::Vec2([x, y], d) => {
                let u = dim_suffix(*d);
                write!(f, "[{x}{u}, {y}{u}]")
            }
            Value::Vec3([x, y, z], d) => {
                let u = dim_suffix(*d);
                write!(f, "[{x}{u}, {y}{u}, {z}{u}]")
            }
            Value::List(items) => {
                write!(f, "[")?;
                for (i, it) in items.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{it}")?;
                }
                write!(f, "]")
            }
            Value::Record(fields) => {
                write!(f, "{{ ")?;
                for (i, (k, v)) in fields.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{k}: {v}")?;
                }
                write!(f, " }}")
            }
            Value::Fn(u) => write!(f, "<fn {}>", u.name),
            Value::Builtin(name) => write!(f, "<builtin {name}>"),
            Value::Unit => write!(f, "()"),
        }
    }
}

pub fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn normalize3(v: [f64; 3]) -> Option<[f64; 3]> {
    let len = dot3(v, v).sqrt();
    if len < 1e-12 {
        None
    } else {
        Some([v[0] / len, v[1] / len, v[2] / len])
    }
}

pub fn transform_point(m: &Mat4, p: [f64; 3]) -> [f64; 3] {
    let a = &m.0;
    [
        a[0] * p[0] + a[1] * p[1] + a[2] * p[2] + a[3],
        a[4] * p[0] + a[5] * p[1] + a[6] * p[2] + a[7],
        a[8] * p[0] + a[9] * p[1] + a[10] * p[2] + a[11],
    ]
}

pub fn transform_dir(m: &Mat4, d: [f64; 3]) -> [f64; 3] {
    let a = &m.0;
    [
        a[0] * d[0] + a[1] * d[1] + a[2] * d[2],
        a[4] * d[0] + a[5] * d[1] + a[6] * d[2],
        a[8] * d[0] + a[9] * d[1] + a[10] * d[2],
    ]
}

pub fn mat4_mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut out = [0.0; 16];
    for r in 0..4 {
        for c in 0..4 {
            out[r * 4 + c] = a.0[r * 4] * b.0[c]
                + a.0[r * 4 + 1] * b.0[4 + c]
                + a.0[r * 4 + 2] * b.0[8 + c]
                + a.0[r * 4 + 3] * b.0[12 + c];
        }
    }
    Mat4(out)
}

pub fn mat4_rotation_xyz(rx: f64, ry: f64, rz: f64) -> Mat4 {
    let (sx, cx) = rx.sin_cos();
    let (sy, cy) = ry.sin_cos();
    let (sz, cz) = rz.sin_cos();
    Mat4([
        cy * cz,
        sx * sy * cz - cx * sz,
        cx * sy * cz + sx * sz,
        0.0,
        cy * sz,
        sx * sy * sz + cx * cz,
        cx * sy * sz - sx * cz,
        0.0,
        -sy,
        sx * cy,
        cx * cy,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
    ])
}

pub fn mat4_rotation_axis(
    axis: [f64; 3],
    angle: f64,
    pivot: [f64; 3],
) -> Result<Mat4, &'static str> {
    let u = normalize3(axis).ok_or("rotation axis cannot be zero")?;
    let (s, c) = angle.sin_cos();
    let t = 1.0 - c;
    let [x, y, z] = u;
    let rot = Mat4([
        t * x * x + c,
        t * x * y - s * z,
        t * x * z + s * y,
        0.0,
        t * x * y + s * z,
        t * y * y + c,
        t * y * z - s * x,
        0.0,
        t * x * z - s * y,
        t * y * z + s * x,
        t * z * z + c,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
    ]);
    let to_orig = Mat4::translation(-pivot[0], -pivot[1], -pivot[2]);
    let back = Mat4::translation(pivot[0], pivot[1], pivot[2]);
    Ok(mat4_mul(&back, &mat4_mul(&rot, &to_orig)))
}

pub fn mat4_mirror(normal: [f64; 3]) -> Result<Mat4, &'static str> {
    let [x, y, z] = normalize3(normal).ok_or("mirror normal cannot be zero")?;
    Ok(Mat4([
        1.0 - 2.0 * x * x,
        -2.0 * x * y,
        -2.0 * x * z,
        0.0,
        -2.0 * y * x,
        1.0 - 2.0 * y * y,
        -2.0 * y * z,
        0.0,
        -2.0 * z * x,
        -2.0 * z * y,
        1.0 - 2.0 * z * z,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
    ]))
}

/// Calcola la trasformazione `attach(child, to, from, offset, spin)` (§6.6).
pub fn compute_attach_mat4(
    fc: &FrameVal,
    ft: &FrameVal,
    is_face: bool,
    offset: [f64; 3],
    spin: f64,
) -> Mat4 {
    let base_mat = if is_face {
        // Frame di accoppiamento Ft' = (origin: Ft.o, x: Ft.x, y: -Ft.y, z: -Ft.z)
        let ft_prime = FrameVal {
            origin: ft.origin,
            x: ft.x,
            y: [-ft.y[0], -ft.y[1], -ft.y[2]],
            z: [-ft.z[0], -ft.z[1], -ft.z[2]],
        };
        // Porta Fc -> mondo e poi mondo -> Ft'
        let fc_inv = Mat4([
            fc.x[0],
            fc.x[1],
            fc.x[2],
            -dot3(fc.x, fc.origin),
            fc.y[0],
            fc.y[1],
            fc.y[2],
            -dot3(fc.y, fc.origin),
            fc.z[0],
            fc.z[1],
            fc.z[2],
            -dot3(fc.z, fc.origin),
            0.0,
            0.0,
            0.0,
            1.0,
        ]);
        mat4_mul(&ft_prime.to_world_mat4(), &fc_inv)
    } else {
        Mat4::translation(
            ft.origin[0] - fc.origin[0],
            ft.origin[1] - fc.origin[1],
            ft.origin[2] - fc.origin[2],
        )
    };

    let spin_mat = if spin.abs() > 1e-12 {
        mat4_rotation_axis(ft.z, spin, ft.origin).unwrap_or(Mat4::IDENTITY)
    } else {
        Mat4::IDENTITY
    };

    let world_offset = [
        offset[0] * ft.x[0] + offset[1] * ft.y[0] + offset[2] * ft.z[0],
        offset[0] * ft.x[1] + offset[1] * ft.y[1] + offset[2] * ft.z[1],
        offset[0] * ft.x[2] + offset[1] * ft.y[2] + offset[2] * ft.z[2],
    ];
    let off_mat = Mat4::translation(world_offset[0], world_offset[1], world_offset[2]);

    mat4_mul(&off_mat, &mat4_mul(&spin_mat, &base_mat))
}

#[cfg(test)]
mod vec_dim_tests {
    use super::*;

    fn len(v: f64) -> Value {
        Value::Qty {
            value: v,
            dim: Dim::LENGTH,
        }
    }

    #[test]
    fn literal_dim_rules() {
        assert_eq!(literal_dim(&[Value::Num(1.0), Value::Num(2.0)]), Dim::NUM);
        assert_eq!(literal_dim(&[len(1.0), Value::Num(0.0)]), Dim::LENGTH);
        assert_eq!(
            literal_dim(&[
                Value::from_dim(1.0, Dim::AREA),
                Value::from_dim(2.0, Dim::AREA)
            ]),
            Dim::AREA
        );
        assert_eq!(
            literal_dim(&[len(1.0), Value::from_dim(2.0, Dim::AREA)]),
            Dim::LENGTH,
            "conflitto: ricade su LENGTH"
        );
    }

    #[test]
    fn vec_dim_reads_dimension() {
        assert_eq!(
            Value::Vec2([1.0, 2.0], Dim::AREA).vec_dim(),
            Some(Dim::AREA)
        );
        assert_eq!(
            Value::Vec3([1.0, 2.0, 3.0], Dim::NUM).vec_dim(),
            Some(Dim::NUM)
        );
        assert_eq!(Value::Num(1.0).vec_dim(), None);
    }

    #[test]
    fn display_uses_unit() {
        assert_eq!(
            format!("{}", Value::Vec2([1.0, 2.0], Dim::LENGTH)),
            "[1mm, 2mm]"
        );
        assert_eq!(format!("{}", Value::Vec2([1.0, 2.0], Dim::NUM)), "[1, 2]");
    }
}
