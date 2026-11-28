# apply_m48e.ps1 - M-48e: f_repeat, f_mirror, lattice graduato (+ ENUMS lattice, status.md)
$ErrorActionPreference = 'Stop'
$root = (Get-Location).Path
$utf8 = New-Object System.Text.UTF8Encoding($false)
$files = @{}

function Get-Text($rel) {
    if (-not $files.ContainsKey($rel)) {
        $p = Join-Path $root $rel
        if (-not (Test-Path $p)) { throw "File non trovato: $rel" }
        $files[$rel] = [System.IO.File]::ReadAllText($p, $utf8)
    }
    return $files[$rel]
}
function Convert-Eol($s, $t) {
    $eol = if ($t.Contains("`r`n")) { "`r`n" } else { "`n" }
    return ($s -replace "`r?`n", $eol)
}
function Replace-Once($rel, $old, $new) {
    $t = Get-Text $rel
    $o = Convert-Eol $old $t
    $n = Convert-Eol $new $t
    $i = $t.IndexOf($o, [System.StringComparison]::Ordinal)
    $preview = $old.Substring(0, [Math]::Min(70, $old.Length))
    if ($i -lt 0) { throw "Ancora NON trovata in ${rel}: $preview" }
    if ($t.IndexOf($o, $i + 1, [System.StringComparison]::Ordinal) -ge 0) { throw "Ancora NON univoca in ${rel}: $preview" }
    $files[$rel] = $t.Substring(0, $i) + $n + $t.Substring($i + $o.Length)
}
function Insert-Before($rel, $anchor, $text) { Replace-Once $rel $anchor ($text + "`n" + $anchor) }
function Insert-After($rel, $anchor, $text)  { Replace-Once $rel $anchor ($anchor + "`n" + $text) }
function Append-Text($rel, $text) {
    $t = Get-Text $rel
    $files[$rel] = $t.TrimEnd() + (Convert-Eol ("`n`n" + $text + "`n") $t)
}

# ---------------------------------------------------------------- forma-ir/node.rs
$node = 'crates\forma-ir\src\node.rs'

Insert-Before $node '    /// Regione 2D canonica (foglia; griglia intera 1e-6 mm).' @'
    /// Ripetizione finita di un campo lungo `axis` (0..2): `count` copie a passo `period` mm a
    /// partire dall'origine (passo negativo = verso l'asse negativo). M-48e.
    FRepeat {
        child: NodeId,
        axis: u8,
        period: f64,
        count: u32,
    },
    /// Specchio di un campo: tiene il semispazio `p[axis] >= offset` e lo riflette. M-48e.
    FMirror {
        child: NodeId,
        axis: u8,
        offset: f64,
    },
    /// Reticolo TPMS con spessore lineare da `t0` a `t1` mm fra le quote `z0` e `z1` lungo
    /// `axis` (costante fuori dall'intervallo). Nodo separato da `FLattice`: gli hash esistenti
    /// non cambiano. M-48e.
    FLatticeGrad {
        child: NodeId,
        cell: f64,
        t0: f64,
        t1: f64,
        axis: u8,
        z0: f64,
        z1: f64,
        kind: u8,
    },
'@

Insert-After $node '            IrOp::FLattice { child, .. } => f(*child),' @'
            IrOp::FRepeat { child, .. }
            | IrOp::FMirror { child, .. }
            | IrOp::FLatticeGrad { child, .. } => f(*child),
'@.TrimEnd()

Insert-After $node '            IrOp::FLattice { child, .. } => *child = f(*child),' @'
            IrOp::FRepeat { child, .. }
            | IrOp::FMirror { child, .. }
            | IrOp::FLatticeGrad { child, .. } => *child = f(*child),
'@.TrimEnd()

Insert-Before $node '            IrOp::Shape2(region) => {' @'
            IrOp::FRepeat {
                child,
                axis,
                period,
                count,
            } => {
                let mut h = IrHasher::new("FRepeat");
                h.update_hash(&child_hash(*child));
                h.update_u32(u32::from(*axis));
                h.update_f64(*period);
                h.update_u32(*count);
                h.finalize()
            }
            IrOp::FMirror {
                child,
                axis,
                offset,
            } => {
                let mut h = IrHasher::new("FMirror");
                h.update_hash(&child_hash(*child));
                h.update_u32(u32::from(*axis));
                h.update_f64(*offset);
                h.finalize()
            }
            IrOp::FLatticeGrad {
                child,
                cell,
                t0,
                t1,
                axis,
                z0,
                z1,
                kind,
            } => {
                let mut h = IrHasher::new("FLatticeGrad");
                h.update_hash(&child_hash(*child));
                h.update_f64(*cell);
                h.update_f64(*t0);
                h.update_f64(*t1);
                h.update_u32(u32::from(*axis));
                h.update_f64(*z0);
                h.update_f64(*z1);
                h.update_u32(u32::from(*kind));
                h.finalize()
            }
'@

# ---------------------------------------------------------------- forma-ir/lib.rs
$ir = 'crates\forma-ir\src\lib.rs'

Insert-After $ir @'
                | IrOp::FBool { .. }
                | IrOp::FSmoothBool { .. }
'@.TrimEnd() @'
                | IrOp::FRepeat { .. }
                | IrOp::FMirror { .. }
                | IrOp::FLatticeGrad { .. }
'@.TrimEnd()

Insert-Before $ir '    /// Solido da un campo. Rifiuta `cell` non finita o non positiva e figli che non sono campi.' @'
    /// Ripetizione finita lungo `axis` (M-48e): `count` copie a passo `period` mm dall'origine.
    /// `count` = 1 restituisce il campo invariato.
    pub fn field_repeat(
        &mut self,
        child: NodeId,
        axis: u8,
        period: f64,
        count: u32,
    ) -> Result<NodeId, &'static str> {
        if axis > 2 {
            return Err("repeat axis must be x, y or z");
        }
        if !period.is_finite() {
            return Err("repeat period must be finite");
        }
        if count == 0 || count > 10_000 {
            return Err("repeat count must be between 1 and 10000");
        }
        if !self.is_field_node(child) {
            return Err("f_repeat expects a field");
        }
        if count == 1 {
            return Ok(child);
        }
        if period == 0.0 {
            return Err("repeat period must be non-zero");
        }
        Ok(self.intern(IrOp::FRepeat {
            child,
            axis,
            period,
            count,
        }))
    }

    /// Specchio di un campo attorno al piano `axis = offset` (M-48e).
    pub fn field_mirror(
        &mut self,
        child: NodeId,
        axis: u8,
        offset: f64,
    ) -> Result<NodeId, &'static str> {
        if axis > 2 {
            return Err("mirror axis must be x, y or z");
        }
        if !offset.is_finite() {
            return Err("mirror offset must be finite");
        }
        if !self.is_field_node(child) {
            return Err("f_mirror expects a field");
        }
        let offset = offset + 0.0;
        Ok(self.intern(IrOp::FMirror {
            child,
            axis,
            offset,
        }))
    }

    /// Reticolo TPMS con spessore lineare `thickness = [t0, t1]` mm fra le quote
    /// `range = [z0, z1]` lungo `axis` (M-48e). Con `t0 == t1` equivale a `field_lattice_kind`.
    pub fn field_lattice_grad(
        &mut self,
        child: NodeId,
        cell: f64,
        thickness: [f64; 2],
        axis: u8,
        range: [f64; 2],
        kind: u8,
    ) -> Result<NodeId, &'static str> {
        let [t0, t1] = thickness;
        let [z0, z1] = range;
        if t0 == t1 {
            return self.field_lattice_kind(child, cell, t0, kind);
        }
        if kind > 2 {
            return Err("unknown lattice kind");
        }
        if axis > 2 {
            return Err("lattice grade axis must be x, y or z");
        }
        if !cell.is_finite() || cell <= 0.0 {
            return Err("lattice period must be finite and > 0");
        }
        if !t0.is_finite() || t0 <= 0.0 || !t1.is_finite() || t1 <= 0.0 {
            return Err("lattice thickness and thickness_end must be finite and > 0");
        }
        if !z0.is_finite() || !z1.is_finite() || z0 == z1 {
            return Err("lattice grade_from and grade_to must be finite and different");
        }
        if !self.is_field_node(child) {
            return Err("field_lattice expects a field");
        }
        let (z0, z1) = (z0 + 0.0, z1 + 0.0);
        Ok(self.intern(IrOp::FLatticeGrad {
            child,
            cell,
            t0,
            t1,
            axis,
            z0,
            z1,
            kind,
        }))
    }
'@

# ---------------------------------------------------------------- forma-kernel/field.rs
$fld = 'crates\forma-kernel\src\field.rs'

Insert-Before $fld @'
    /// 0 intersezione, 1 sottrazione, 2 unione.
    Bool {
'@.TrimEnd() @'
    /// Ripetizione finita (M-48e), vedi `IrOp::FRepeat`.
    Repeat {
        child: Box<Sdf>,
        axis: u8,
        period: f64,
        count: u32,
    },
    /// Specchio (M-48e), vedi `IrOp::FMirror`.
    Mirror {
        child: Box<Sdf>,
        axis: u8,
        offset: f64,
    },
    /// Reticolo graduato (M-48e), vedi `IrOp::FLatticeGrad`.
    LatticeGrad {
        child: Box<Sdf>,
        cell: f64,
        t0: f64,
        t1: f64,
        axis: u8,
        z0: f64,
        z1: f64,
        kind: u8,
    },
'@.TrimEnd()

Insert-Before $fld '            Sdf::Bool { a, b, op } => {' @'
            Sdf::Repeat {
                child,
                axis,
                period,
                count,
            } => {
                let a = *axis as usize;
                let s = (p[a] / period).round().clamp(0.0, (*count - 1) as f64);
                let mut q = p;
                q[a] = p[a] - period * s;
                child.eval(q)
            }
            Sdf::Mirror {
                child,
                axis,
                offset,
            } => {
                let a = *axis as usize;
                let mut q = p;
                q[a] = offset + (p[a] - offset).abs();
                child.eval(q)
            }
            Sdf::LatticeGrad {
                child,
                cell,
                t0,
                t1,
                axis,
                z0,
                z1,
                kind,
            } => {
                let u = ((p[*axis as usize] - z0) / (z1 - z0)).clamp(0.0, 1.0);
                let t = t0 + (t1 - t0) * u;
                child.eval(p).max(tpms_sheet(*kind, p, *cell, t))
            }
'@.TrimEnd()

Insert-Before $fld '            IrOp::FBool { a, b, op } => Ok(Sdf::Bool {' @'
            IrOp::FRepeat {
                child,
                axis,
                period,
                count,
            } => {
                if !(period.is_finite() && *period != 0.0 && *count >= 1 && *axis <= 2) {
                    return Err(KernelError::InvalidDimensions(
                        "repeat needs a finite non-zero period and a valid axis",
                    ));
                }
                Ok(Sdf::Repeat {
                    child: Box::new(Sdf::from_ir(arena, *child, solids)?),
                    axis: *axis,
                    period: *period,
                    count: *count,
                })
            }
            IrOp::FMirror {
                child,
                axis,
                offset,
            } => {
                if !(offset.is_finite() && *axis <= 2) {
                    return Err(KernelError::InvalidDimensions(
                        "mirror needs a finite offset and a valid axis",
                    ));
                }
                Ok(Sdf::Mirror {
                    child: Box::new(Sdf::from_ir(arena, *child, solids)?),
                    axis: *axis,
                    offset: *offset,
                })
            }
            IrOp::FLatticeGrad {
                child,
                cell,
                t0,
                t1,
                axis,
                z0,
                z1,
                kind,
            } => {
                if *kind > 2 || *axis > 2 {
                    return Err(KernelError::InvalidDimensions(
                        "unknown lattice kind or grade axis",
                    ));
                }
                if !(cell.is_finite()
                    && *cell > 0.0
                    && t0.is_finite()
                    && *t0 > 0.0
                    && t1.is_finite()
                    && *t1 > 0.0
                    && z0.is_finite()
                    && z1.is_finite()
                    && z0 != z1)
                {
                    return Err(KernelError::InvalidDimensions(
                        "graded lattice needs finite period, thickness > 0 and a non-empty range",
                    ));
                }
                Ok(Sdf::LatticeGrad {
                    child: Box::new(Sdf::from_ir(arena, *child, solids)?),
                    cell: *cell,
                    t0: *t0,
                    t1: *t1,
                    axis: *axis,
                    z0: *z0,
                    z1: *z1,
                    kind: *kind,
                })
            }
'@.TrimEnd()

Replace-Once $fld '        IrOp::FShell { child, .. } | IrOp::FLattice { child, .. } => field_extent(arena, *child),' @'
        IrOp::FShell { child, .. }
        | IrOp::FLattice { child, .. }
        | IrOp::FLatticeGrad { child, .. } => field_extent(arena, *child),
        IrOp::FRepeat {
            child,
            axis,
            period,
            count,
        } => {
            let (mut lo, mut hi) = field_extent(arena, *child)?;
            let a = *axis as usize;
            let span = *period * f64::from(*count - 1);
            if span >= 0.0 {
                hi[a] += span;
            } else {
                lo[a] += span;
            }
            Ok((lo, hi))
        }
        IrOp::FMirror {
            child,
            axis,
            offset,
        } => {
            let (mut lo, hi) = field_extent(arena, *child)?;
            let a = *axis as usize;
            if hi[a] < *offset {
                return Err(KernelError::InvalidDimensions(
                    "f_mirror: the field lies entirely below `offset`, nothing to mirror",
                ));
            }
            lo[a] = 2.0 * *offset - hi[a];
            Ok((lo, hi))
        }
'@.TrimEnd()

Append-Text $fld @'
#[cfg(test)]
mod m48e_tests {
    use super::*;

    fn sphere(r: f64) -> Box<Sdf> {
        Box::new(Sdf::Sphere { r })
    }

    #[test]
    fn repeat_starts_at_origin_and_stops_after_count() {
        let f = Sdf::Repeat {
            child: sphere(1.0),
            axis: 0,
            period: 4.0,
            count: 3,
        };
        for x in [0.0, 4.0, 8.0] {
            assert!(f.eval([x, 0.0, 0.0]) < 0.0, "copy at {x}");
        }
        for x in [12.0, -4.0, 2.0] {
            assert!(f.eval([x, 0.0, 0.0]) > 0.0, "no copy at {x}");
        }
        let g = Sdf::Repeat {
            child: sphere(1.0),
            axis: 0,
            period: -4.0,
            count: 3,
        };
        assert!(g.eval([-8.0, 0.0, 0.0]) < 0.0);
        assert!(g.eval([4.0, 0.0, 0.0]) > 0.0);
    }

    #[test]
    fn mirror_is_symmetric_and_deterministic() {
        let f = Sdf::Mirror {
            child: Box::new(Sdf::Translate {
                child: sphere(1.0),
                by: [3.0, 0.0, 0.0],
            }),
            axis: 0,
            offset: 0.0,
        };
        assert!(f.eval([3.0, 0.0, 0.0]) < 0.0);
        assert!(f.eval([-3.0, 0.0, 0.0]) < 0.0);
        assert!(f.eval([0.0, 0.0, 0.0]) > 0.0);
        assert_eq!(
            f.eval([-2.5, 0.2, 0.1]).to_bits(),
            f.eval([2.5, 0.2, 0.1]).to_bits()
        );
    }

    #[test]
    fn extents_cover_repeat_and_mirror() {
        let mut a = IrArena::new();
        let s = a.field_sphere(1.0).unwrap();
        let rep = a.field_repeat(s, 0, 4.0, 3).unwrap();
        let (lo, hi) = field_extent(&a, rep).unwrap();
        assert_eq!((lo[0], hi[0]), (-1.0, 9.0));
        assert!(a.field_repeat(s, 0, 4.0, 1).unwrap() == s);
        let t = a.field_translate(s, [3.0, 0.0, 0.0]).unwrap();
        let m = a.field_mirror(t, 0, 0.0).unwrap();
        let (lo, hi) = field_extent(&a, m).unwrap();
        assert_eq!((lo[0], hi[0]), (-4.0, 4.0));
        let far = a.field_translate(s, [-5.0, 0.0, 0.0]).unwrap();
        let bad = a.field_mirror(far, 0, 0.0).unwrap();
        assert!(field_extent(&a, bad).is_err());
    }

    #[test]
    fn graded_lattice_is_thicker_where_asked() {
        let f = Sdf::LatticeGrad {
            child: Box::new(Sdf::Sphere { r: 1000.0 }),
            cell: 5.0,
            t0: 0.2,
            t1: 2.0,
            axis: 2,
            z0: 0.0,
            z1: 10.0,
            kind: 0,
        };
        let count = |z: f64| {
            let mut n = 0;
            let mut x = -5.0;
            while x < 5.0 {
                let mut y = -5.0;
                while y < 5.0 {
                    if f.eval([x, y, z]) < 0.0 {
                        n += 1;
                    }
                    y += 0.37;
                }
                x += 0.37;
            }
            n
        };
        assert!(count(10.0) > count(0.0), "thick end has more material");
        assert!(count(20.0) > count(0.0), "constant beyond the range");
    }
}
'@

# ---------------------------------------------------------------- forma-kernel/bounds.rs
Insert-After 'crates\forma-kernel\src\bounds.rs' '        | IrOp::FNoise { .. }' @'
        | IrOp::FRepeat { .. }
        | IrOp::FMirror { .. }
        | IrOp::FLatticeGrad { .. }
'@.TrimEnd()

# ---------------------------------------------------------------- forma-eval/stdlib.rs
$std = 'crates\forma-eval\src\stdlib.rs'

Replace-Once $std @'
    let f = ctx
        .arena
        .field_lattice_kind(src, period, thickness, kind)
        .map_err(|e| format!("E5332: {e}"))?;
'@.TrimEnd() @'
    let f = match get_arg(args, usize::MAX, "thickness_end") {
        None => {
            for n in ["grade_axis", "grade_from", "grade_to"] {
                if get_arg(args, usize::MAX, n).is_some() {
                    return Err(format!("E5313: `{n}` needs `thickness_end`"));
                }
            }
            ctx.arena.field_lattice_kind(src, period, thickness, kind)
        }
        Some(v) => {
            let t1 = v
                .as_f64()
                .ok_or("E4010: `thickness_end` expects a length")?;
            let axis = axis_named(args, "grade_axis", 2)?;
            let z0 = get_arg(args, usize::MAX, "grade_from")
                .and_then(Value::as_f64)
                .ok_or("E5313: `thickness_end` needs `grade_from` and `grade_to`")?;
            let z1 = get_arg(args, usize::MAX, "grade_to")
                .and_then(Value::as_f64)
                .ok_or("E5313: `thickness_end` needs `grade_from` and `grade_to`")?;
            ctx.arena
                .field_lattice_grad(src, period, [thickness, t1], axis, [z0, z1], kind)
        }
    }
    .map_err(|e| format!("E5332: {e}"))?;
'@.TrimEnd()

Insert-Before $std "fn displace_solid(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {" @'
/// Asse testuale ("x", "y", "z") di un parametro con nome; `default` se assente.
fn axis_named(args: &[EvalArg], name: &str, default: u8) -> Result<u8, String> {
    match get_arg(args, usize::MAX, name) {
        None => Ok(default),
        Some(v) => match v.as_str() {
            Some("x") => Ok(0),
            Some("y") => Ok(1),
            Some("z") => Ok(2),
            _ => Err(format!("E4013: `{name}` must be \"x\", \"y\" or \"z\"")),
        },
    }
}

'@.TrimEnd()

Insert-Before $std '        "field_union" => {' @'
        "f_repeat" => {
            let f = req_field(args, 0, "field")?;
            let period = req_f64(args, 1, "period")?;
            let count = match get_arg(args, 2, "count") {
                Some(Value::Int(i)) => *i,
                Some(_) => return Err("E4010: `count` expects an integer".into()),
                None => return Err("E5313: missing `count`".into()),
            };
            if !(1..=10_000).contains(&count) {
                return Err("E5332: `count` must be between 1 and 10000".into());
            }
            let axis = axis_named(args, "axis", 0)?;
            let id = ctx
                .arena
                .field_repeat(f, axis, period, count as u32)
                .map_err(|e| format!("E5332: {e}"))?;
            Ok(Value::Field(id))
        }
        "f_mirror" => {
            let f = req_field(args, 0, "field")?;
            let axis = axis_named(args, "axis", 0)?;
            let offset = get_arg(args, usize::MAX, "offset")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let id = ctx
                .arena
                .field_mirror(f, axis, offset)
                .map_err(|e| format!("E5332: {e}"))?;
            Ok(Value::Field(id))
        }
'@.TrimEnd()

# ---------------------------------------------------------------- registro, docs, resolver, typeck
$reg = 'crates\forma-builtins\src\lib.rs'

Insert-Before $reg @'
    m(
        "field_union",
'@.TrimEnd() @'
    m(
        "f_repeat",
        "std::ops",
        Kind::Field,
        &[
            Param::req("field", Kind::Field, 0),
            Param::req("period", Length, 1),
            Param::req("count", Int, 2),
            Param::named("axis", Str, "\"x\""),
        ],
    ),
    m(
        "f_mirror",
        "std::ops",
        Kind::Field,
        &[
            Param::req("field", Kind::Field, 0),
            Param::named("axis", Str, "\"x\""),
            Param::named("offset", Length, "0mm"),
        ],
    ),
'@.TrimEnd()

Insert-After $reg '            Param::named("kind", Str, "\"gyroid\""),' @'
            Param::named("thickness_end", Length, "(= thickness)"),
            Param::named("grade_axis", Str, "\"z\""),
            Param::named("grade_from", Length, "(with thickness_end)"),
            Param::named("grade_to", Length, "(with thickness_end)"),
'@.TrimEnd()

$enumsHit = Select-String -Path 'crates\forma-builtins\src\*.rs' -Pattern 'static ENUMS|const ENUMS' | Select-Object -First 1
if (-not $enumsHit) { throw 'Tabella ENUMS non trovata in crates\forma-builtins\src' }
$enumsRel = $enumsHit.Path.Substring($root.Length + 1)
Insert-Before $enumsRel '    ("loft", "interp", &["linear", "smooth"]),' @'
    ("f_repeat", "axis", &["x", "y", "z"]),
    ("f_mirror", "axis", &["x", "y", "z"]),
    ("lattice", "kind", &["gyroid", "schwarz-p", "diamond"]),
    ("lattice", "grade_axis", &["x", "y", "z"]),
'@.TrimEnd()

Insert-Before 'crates\forma-builtins\src\docs.rs' @'
    (
        "field_union",
'@.TrimEnd() @'
    (
        "f_repeat",
        "Finite repetition of a field along one axis: count copies spaced by period, the first one in place (a negative period goes the other way). Chain calls for a grid. The result is valid for sign and meshing, not an exact distance.",
        r#"field_to_solid(f_repeat(field_sphere(r: 2mm), period: 6mm, count: 3), quality: "draft")"#,
    ),
    (
        "f_mirror",
        "Mirrors a field across the plane axis = offset: the half at or above offset is kept and reflected onto the other side. The field must reach above offset.",
        r#"field_to_solid(f_mirror(move(field_sphere(r: 2mm), by: [3mm, 0mm, 0mm]), axis: "x"), quality: "draft")"#,
    ),
'@.TrimEnd()

Insert-After 'crates\forma-resolve\src\builtins.rs' '    "field_worley",' @'
    "f_repeat",
    "f_mirror",
'@.TrimEnd()

Insert-After 'crates\forma-typeck\src\lib.rs' '            | "field_worley"' @'
            | "f_repeat"
            | "f_mirror"
'@.TrimEnd()

# ---------------------------------------------------------------- param_effects
Insert-Before 'crates\forma-core\tests\param_effects.rs' @'
    (
        "blend.quality",
'@.TrimEnd() @'
    (
        "f_repeat.axis",
        r#"field_to_solid(f_repeat(field_sphere(r: 2mm), period: 6mm, count: 3), quality: "draft")"#,
        r#"field_to_solid(f_repeat(field_sphere(r: 2mm), period: 6mm, count: 3, axis: "y"), quality: "draft")"#,
    ),
    (
        "f_mirror.axis",
        r#"field_to_solid(f_mirror(move(field_sphere(r: 2mm), by: [3mm, 0mm, 0mm])), quality: "draft")"#,
        r#"field_to_solid(f_mirror(move(field_sphere(r: 2mm), by: [3mm, 0mm, 0mm]), axis: "y"), quality: "draft")"#,
    ),
    (
        "f_mirror.offset",
        r#"field_to_solid(f_mirror(move(field_sphere(r: 2mm), by: [3mm, 0mm, 0mm])), quality: "draft")"#,
        r#"field_to_solid(f_mirror(move(field_sphere(r: 2mm), by: [3mm, 0mm, 0mm]), offset: 1mm), quality: "draft")"#,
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
'@.TrimEnd()

# ---------------------------------------------------------------- docs/status.md
$stat = 'docs\status.md'
Replace-Once $stat 'Ultimo aggiornamento: 28/11/2026 (M-48c).' 'Ultimo aggiornamento: 28/11/2026 (M-48e).'
Replace-Once $stat 'WIP: M-48a fatto:' 'DONE: M-48a fatto:'
Replace-Once $stat 'Restano M-48d (`noise`/`worley` con seed), M-48e (lattice graduato, `f_repeat`/`f_mirror`) | M-30, M-32 |' @'
M-48d fatto: `field_noise(scale, seed:, amp:, bias:)` (rumore di valore, `FNoise` kind 0) e `field_worley(scale, seed:, r:)` (kind 1), campi illimitati (da intersecare o sottrarre con un campo limitato, altrimenti errore in `field_extent`); PRNG a interi (splitmix64), `seed` obbligatorio (`E5313`); test `m48d_*` in `crates/forma-core/tests/m48d_noise.rs`, casi `param_effects`. M-48e fatto: `f_repeat(field, period, count, axis:)` (nodo `FRepeat`, `count` copie dall'origine su un asse, si concatena per piu' assi), `f_mirror(field, axis:, offset:)` (nodo `FMirror`, tiene il semispazio `>= offset`, errore se il campo sta tutto sotto), `lattice(thickness_end:, grade_axis:, grade_from:, grade_to:)` (nodo `FLatticeGrad`, spessore lineare, costante fuori intervallo; con `thickness_end == thickness` stesso hash del `lattice` normale; `grade_*` senza `thickness_end` = `E5313`); `lattice.kind` e `grade_axis` in `ENUMS`; test `m48e_*` in `crates/forma-core/tests/m48e_fields.rs` e `m48e_tests` in `field.rs`, casi `param_effects` | M-30, M-32 |
'@.TrimEnd()
Replace-Once $stat '`lattice.kind` non e'' nella tabella `enums.rs` (solo `E4013` dell''evaluator).' '`lattice.kind` e'' ora nella tabella `ENUMS` (M-48e).'
Insert-Before $stat '- Pulizia: commenti con caratteri corrotti' @'
- M-48e: `f_repeat` ripete su un asse per volta, con passo dall'origine; il campo ripetuto e il campo specchiato non sono distanze esatte (valgono per segno e meshing); un `field_plane` dentro `f_repeat`/`f_mirror` non ha bound (errore). `lattice` graduato: lo spessore e' lineare fra `grade_from` e `grade_to`, quindi vale la stessa normalizzazione approssimata di `TPMS_GRAD`. Mancano ricette cookbook per `f_repeat`, `f_mirror` e `lattice` graduato.
'@.TrimEnd()

# ---------------------------------------------------------------- nuovo file di test
$testRel = 'crates\forma-core\tests\m48e_fields.rs'
$testPath = Join-Path $root $testRel
if (Test-Path $testPath) { throw "Esiste gia': $testRel" }
$testText = @'
//! M-48e: `f_repeat`, `f_mirror` e `lattice` graduato.

use forma_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("forma 1.2;\npart P() {{\n{body}\n}}\n");
    build_source("m48e.forma", &src, &BuildOptions::default())
}

fn diags(o: &BuildOutput) -> String {
    o.diagnostic_report
        .diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.code, d.message))
        .collect::<Vec<_>>()
        .join(" | ")
}

fn ok(body: &str) {
    let o = build(body);
    assert!(o.exit_code == 0, "{}", diags(&o));
}

#[test]
fn m48e_repeat_multiplies_the_volume() {
    ok(r#"
    let one = field_to_solid(field_sphere(r: 2mm), quality: "draft");
    let row = field_to_solid(f_repeat(field_sphere(r: 2mm), period: 8mm, count: 3), quality: "draft");
    let single = field_to_solid(f_repeat(field_sphere(r: 2mm), period: 8mm, count: 1), quality: "draft");
    assert volume(row) > volume(one) * 2.5, "three copies";
    assert volume(row) < volume(one) * 3.5, "no more than three";
    assert volume(single) == volume(one), "count 1 is the identity";
    one"#);
}

#[test]
fn m48e_repeat_chains_over_axes() {
    ok(r#"
    let one = field_to_solid(field_sphere(r: 2mm), quality: "draft");
    let row = f_repeat(field_sphere(r: 2mm), period: 8mm, count: 2);
    let grid = field_to_solid(f_repeat(row, period: 8mm, count: 2, axis: "y"), quality: "draft");
    assert volume(grid) > volume(one) * 3.4, "four copies";
    assert volume(grid) < volume(one) * 4.6, "no more than four";
    one"#);
}

#[test]
fn m48e_mirror_doubles_and_rejects_empty_side() {
    ok(r#"
    let half = move(field_sphere(r: 2mm), by: [3mm, 0mm, 0mm]);
    let one = field_to_solid(half, quality: "draft");
    let both = field_to_solid(f_mirror(half, axis: "x"), quality: "draft");
    assert volume(both) > volume(one) * 1.6, "mirrored copy";
    assert volume(both) < volume(one) * 2.4, "only one mirrored copy";
    one"#);
    let o = build(
        r#"let f = field_to_solid(f_mirror(move(field_sphere(r: 1mm), by: [-5mm, 0mm, 0mm])), quality: "draft"); box([1mm, 1mm, 1mm])"#,
    );
    assert!(o.exit_code != 0, "{}", diags(&o));
}

#[test]
fn m48e_graded_lattice_sits_between_thin_and_thick() {
    ok(r#"
    let thin = lattice(sphere(d: 12mm), period: 6mm, thickness: 1mm, quality: "draft");
    let thick = lattice(sphere(d: 12mm), period: 6mm, thickness: 3mm, quality: "draft");
    let grad = lattice(sphere(d: 12mm), period: 6mm, thickness: 1mm, thickness_end: 3mm, grade_from: -6mm, grade_to: 6mm, quality: "draft");
    let same = lattice(sphere(d: 12mm), period: 6mm, thickness: 1mm, thickness_end: 1mm, grade_from: -6mm, grade_to: 6mm, quality: "draft");
    assert volume(grad) > volume(thin), "thicker than the thin lattice";
    assert volume(grad) < volume(thick), "thinner than the thick lattice";
    assert volume(same) == volume(thin), "equal thickness is the plain lattice";
    grad"#);
}

#[test]
fn m48e_grade_parameters_are_checked() {
    let o = build(r#"lattice(sphere(d: 10mm), period: 5mm, thickness: 1mm, thickness_end: 2mm)"#);
    assert!(diags(&o).contains("E5313"), "{}", diags(&o));
    let o = build(
        r#"lattice(sphere(d: 10mm), period: 5mm, thickness: 1mm, grade_from: 0mm, grade_to: 5mm)"#,
    );
    assert!(diags(&o).contains("E5313"), "{}", diags(&o));
    let o = build(
        r#"lattice(sphere(d: 10mm), period: 5mm, thickness: 1mm, thickness_end: 2mm, grade_axis: "w", grade_from: 0mm, grade_to: 5mm)"#,
    );
    assert!(diags(&o).contains("E4013"), "{}", diags(&o));
}
'@
[System.IO.File]::WriteAllText($testPath, ($testText -replace "`r`n", "`n"), $utf8)

# ---------------------------------------------------------------- scrittura finale
foreach ($k in $files.Keys) {
    [System.IO.File]::WriteAllText((Join-Path $root $k), $files[$k], $utf8)
}
Write-Host "OK: modificati $($files.Count) file + creato $testRel" -ForegroundColor Green
$files.Keys | Sort-Object | ForEach-Object { "  $_" }