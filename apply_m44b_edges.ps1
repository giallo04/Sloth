# apply_m44b_edges.ps1 - M-44b: filtri di posizione (above/below/pos_axis) per edges/fillet/chamfer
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

# ---------------------------------------------------------------- forma-ir/node.rs
$node = 'crates\forma-ir\src\node.rs'

Replace-Once $node @'
    FEdges {
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        kind: u8,
        radius: f64,
    },
'@ @'
    FEdges {
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        kind: u8,
        radius: f64,
        /// Filtro di posizione (M-44b): `(asse, min, max)`; lo spigolo deve stare interamente
        /// nell'intervallo. Nell'hash solo se presente.
        pos: Option<(u8, f64, f64)>,
    },
'@

Replace-Once $node @'
    FChamfer {
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        c: f64,
    },
'@ @'
    FChamfer {
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        c: f64,
        /// Filtro di posizione (M-44b), come in `FEdges`.
        pos: Option<(u8, f64, f64)>,
    },
'@

Replace-Once $node @'
            IrOp::FEdges {
                solid,
                cos_angle,
                dir,
                kind,
                radius,
            } => {
                let mut h = IrHasher::new("FEdges");
                h.update_hash(&child_hash(*solid));
                h.update_f64(*cos_angle);
                h.update_u32(u32::from(*dir));
                h.update_u32(u32::from(*kind));
                h.update_f64(*radius);
                h.finalize()
            }
'@ @'
            IrOp::FEdges {
                solid,
                cos_angle,
                dir,
                kind,
                radius,
                pos,
            } => {
                let mut h = IrHasher::new("FEdges");
                h.update_hash(&child_hash(*solid));
                h.update_f64(*cos_angle);
                h.update_u32(u32::from(*dir));
                h.update_u32(u32::from(*kind));
                h.update_f64(*radius);
                if let Some((axis, lo, hi)) = pos {
                    h.update_u32(u32::from(*axis));
                    h.update_f64(*lo);
                    h.update_f64(*hi);
                }
                h.finalize()
            }
'@

Replace-Once $node @'
            IrOp::FChamfer {
                solid,
                cos_angle,
                dir,
                c,
            } => {
                let mut h = IrHasher::new("FChamfer");
                h.update_hash(&child_hash(*solid));
                h.update_f64(*cos_angle);
                h.update_u32(u32::from(*dir));
                h.update_f64(*c);
                h.finalize()
            }
'@ @'
            IrOp::FChamfer {
                solid,
                cos_angle,
                dir,
                c,
                pos,
            } => {
                let mut h = IrHasher::new("FChamfer");
                h.update_hash(&child_hash(*solid));
                h.update_f64(*cos_angle);
                h.update_u32(u32::from(*dir));
                h.update_f64(*c);
                if let Some((axis, lo, hi)) = pos {
                    h.update_u32(u32::from(*axis));
                    h.update_f64(*lo);
                    h.update_f64(*hi);
                }
                h.finalize()
            }
'@

# ---------------------------------------------------------------- forma-ir/lib.rs
$ir = 'crates\forma-ir\src\lib.rs'

Insert-Before $ir '    /// Regione di capsule attorno agli spigoli vivi di `solid` (M-44).' @'
    fn norm_pos(
        pos: Option<(u8, f64, f64)>,
    ) -> Result<Option<(u8, f64, f64)>, &'static str> {
        match pos {
            None => Ok(None),
            Some((axis, lo, hi)) => {
                if axis > 2 {
                    return Err("edge position axis must be x, y or z");
                }
                if !lo.is_finite() || !hi.is_finite() || lo > hi {
                    return Err("edge position range must be finite with above <= below");
                }
                Ok(Some((axis, lo + 0.0, hi + 0.0)))
            }
        }
    }

'@.TrimEnd()

Replace-Once $ir @'
    pub fn field_edges(
        &mut self,
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        kind: u8,
        radius: f64,
    ) -> Result<NodeId, &'static str> {
        if self.is_field_node(solid) {
            return Err("edges expects a solid");
        }
'@ @'
    pub fn field_edges(
        &mut self,
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        kind: u8,
        radius: f64,
    ) -> Result<NodeId, &'static str> {
        self.field_edges_pos(solid, cos_angle, dir, kind, radius, None)
    }

    /// Come `field_edges` con filtro di posizione `(asse, min, max)` (M-44b).
    pub fn field_edges_pos(
        &mut self,
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        kind: u8,
        radius: f64,
        pos: Option<(u8, f64, f64)>,
    ) -> Result<NodeId, &'static str> {
        if self.is_field_node(solid) {
            return Err("edges expects a solid");
        }
        let pos = Self::norm_pos(pos)?;
'@

Replace-Once $ir @'
        Ok(self.intern(IrOp::FEdges {
            solid,
            cos_angle,
            dir,
            kind,
            radius,
        }))
'@ @'
        Ok(self.intern(IrOp::FEdges {
            solid,
            cos_angle,
            dir,
            kind,
            radius,
            pos,
        }))
'@

Replace-Once $ir @'
    pub fn field_chamfer(
        &mut self,
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        c: f64,
    ) -> Result<NodeId, &'static str> {
        if self.is_field_node(solid) {
            return Err("chamfer expects a solid");
        }
'@ @'
    pub fn field_chamfer(
        &mut self,
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        c: f64,
    ) -> Result<NodeId, &'static str> {
        self.field_chamfer_pos(solid, cos_angle, dir, c, None)
    }

    /// Come `field_chamfer` con filtro di posizione `(asse, min, max)` (M-44b).
    pub fn field_chamfer_pos(
        &mut self,
        solid: NodeId,
        cos_angle: f64,
        dir: u8,
        c: f64,
        pos: Option<(u8, f64, f64)>,
    ) -> Result<NodeId, &'static str> {
        if self.is_field_node(solid) {
            return Err("chamfer expects a solid");
        }
        let pos = Self::norm_pos(pos)?;
'@

Replace-Once $ir @'
        Ok(self.intern(IrOp::FChamfer {
            solid,
            cos_angle,
            dir,
            c,
        }))
'@ @'
        Ok(self.intern(IrOp::FChamfer {
            solid,
            cos_angle,
            dir,
            c,
            pos,
        }))
'@

# ---------------------------------------------------------------- forma-kernel/field.rs
$fld = 'crates\forma-kernel\src\field.rs'

Replace-Once $fld 'pub fn collect_edges(mesh: &Mesh, cos_angle: f64, dir: u8, kind: u8) -> Vec<EdgeSeg> {' @'
pub fn collect_edges(mesh: &Mesh, cos_angle: f64, dir: u8, kind: u8) -> Vec<EdgeSeg> {
    collect_edges_pos(mesh, cos_angle, dir, kind, None)
}

/// Come `collect_edges`, con filtro di posizione `(asse, min, max)` (M-44b): tiene solo gli
/// spigoli i cui due estremi stanno lungo l'asse dentro `[min, max]` (tolleranza 1e-6 mm).
pub fn collect_edges_pos(
    mesh: &Mesh,
    cos_angle: f64,
    dir: u8,
    kind: u8,
    pos: Option<(u8, f64, f64)>,
) -> Vec<EdgeSeg> {
'@.TrimEnd()

Replace-Once $fld @'
        out.push(EdgeSeg {
            a,
            b,
            n1,
            n2,
            convex,
        });
'@ @'
        if let Some((axis, lo, hi)) = pos {
            let (u, v) = (a[axis as usize], b[axis as usize]);
            if u.min(v) < lo - 1.0e-6 || u.max(v) > hi + 1.0e-6 {
                continue;
            }
        }
        out.push(EdgeSeg {
            a,
            b,
            n1,
            n2,
            convex,
        });
'@

Replace-Once $fld @'
            IrOp::FEdges {
                solid,
                cos_angle,
                dir,
                kind,
                radius,
            } => {
                if !(radius.is_finite() && *radius > 0.0) {
'@ @'
            IrOp::FEdges {
                solid,
                cos_angle,
                dir,
                kind,
                radius,
                pos,
            } => {
                if !(radius.is_finite() && *radius > 0.0) {
'@

Replace-Once $fld '                let segs = collect_edges(&mesh, *cos_angle, *dir, *kind);' '                let segs = collect_edges_pos(&mesh, *cos_angle, *dir, *kind, *pos);'

Replace-Once $fld @'
            IrOp::FChamfer {
                solid,
                cos_angle,
                dir,
                c,
            } => {
                if !(c.is_finite() && *c > 0.0) {
'@ @'
            IrOp::FChamfer {
                solid,
                cos_angle,
                dir,
                c,
                pos,
            } => {
                if !(c.is_finite() && *c > 0.0) {
'@

Replace-Once $fld '                let segs = collect_edges(&mesh, *cos_angle, *dir, 1);' '                let segs = collect_edges_pos(&mesh, *cos_angle, *dir, 1, *pos);'

# ---------------------------------------------------------------- forma-eval/stdlib.rs
$std = 'crates\forma-eval\src\stdlib.rs'

Insert-Before $std 'fn edge_params(' @'
/// Filtro di posizione di `edges` (M-44b): `above`/`below` sono quote lungo `pos_axis`
/// (default z); uno spigolo e' scelto se sta interamente nell'intervallo.
fn edge_pos_args(args: &[EvalArg]) -> Result<Option<(u8, f64, f64)>, String> {
    let above = get_arg(args, usize::MAX, "above");
    let below = get_arg(args, usize::MAX, "below");
    let axis_arg = get_arg(args, usize::MAX, "pos_axis");
    if above.is_none() && below.is_none() {
        if axis_arg.is_some() {
            return Err("E5313: `pos_axis` needs `above` or `below`".into());
        }
        return Ok(None);
    }
    let axis: u8 = match axis_arg.map(Value::as_str) {
        None => 2,
        Some(Some("x")) => 0,
        Some(Some("y")) => 1,
        Some(Some("z")) => 2,
        _ => return Err("E4013: `pos_axis` must be \"x\", \"y\" or \"z\"".into()),
    };
    let bound = |v: Option<&Value>, name: &str, open: f64| -> Result<f64, String> {
        match v {
            None => Ok(open),
            Some(v) => v
                .as_f64()
                .filter(|x| x.is_finite())
                .ok_or_else(|| format!("E4010: `{name}` expects a length")),
        }
    };
    let lo = bound(above, "above", -1.0e30)?;
    let hi = bound(below, "below", 1.0e30)?;
    if lo > hi {
        return Err("E5332: `above` must not exceed `below`".into());
    }
    Ok(Some((axis, lo, hi)))
}

/// Filtro di posizione memorizzato in un nodo `FEdges`.
fn edge_pos_of(ctx: &EvalContext<'_>, id: forma_ir::NodeId) -> Option<(u8, f64, f64)> {
    match &ctx.arena.get(id).op {
        forma_ir::IrOp::FEdges { pos, .. } => *pos,
        _ => None,
    }
}

'@.TrimEnd()

Replace-Once $std @'
    let (cos, dir, kind) = edge_select_args(args)?;
    let r = match get_arg(args, usize::MAX, "r") {
'@ @'
    let (cos, dir, kind) = edge_select_args(args)?;
    let pos = edge_pos_args(args)?;
    let r = match get_arg(args, usize::MAX, "r") {
'@

Replace-Once $std '        .field_edges(node, cos, dir, kind, r)' '        .field_edges_pos(node, cos, dir, kind, r, pos)'

Replace-Once $std '    let (esolid, cos, dir, ekind) = edge_params(ctx, eid)?;' @'
    let (esolid, cos, dir, ekind) = edge_params(ctx, eid)?;
    let pos = edge_pos_of(ctx, eid);
'@.TrimEnd()

Replace-Once $std '        .field_edges(esolid, cos, dir, ekind, 2.0 * r)' '        .field_edges_pos(esolid, cos, dir, ekind, 2.0 * r, pos)'

Replace-Once $std @'
    let (esolid, cos, dir) = match get_arg(args, usize::MAX, "edges") {
        Some(Value::Field(eid)) => {
            let (s, cs, d, _) = edge_params(ctx, *eid)?;
            (s, cs, d)
        }
        Some(_) => return Err("E4010: `edges` expects the result of `edges(...)`".into()),
        None => (src, libm::cos(30.0_f64 * std::f64::consts::PI / 180.0), 0u8),
    };
'@ @'
    let (esolid, cos, dir, pos) = match get_arg(args, usize::MAX, "edges") {
        Some(Value::Field(eid)) => {
            let (s, cs, d, _) = edge_params(ctx, *eid)?;
            (s, cs, d, edge_pos_of(ctx, *eid))
        }
        Some(_) => return Err("E4010: `edges` expects the result of `edges(...)`".into()),
        None => (
            src,
            libm::cos(30.0_f64 * std::f64::consts::PI / 180.0),
            0u8,
            None,
        ),
    };
'@

Replace-Once $std '        .field_chamfer(esolid, cos, dir, c)' '        .field_chamfer_pos(esolid, cos, dir, c, pos)'

# ---------------------------------------------------------------- registro, ENUMS
Insert-After 'crates\forma-builtins\src\lib.rs' @'
            Param::named("kind", Str, "\"any\""),
            Param::named("r", Length, "1mm"),
'@.TrimEnd() @'
            Param::named("above", Length, "(none)"),
            Param::named("below", Length, "(none)"),
            Param::named("pos_axis", Str, "\"z\""),
'@.TrimEnd()

$enumsHit = Select-String -Path 'crates\forma-builtins\src\*.rs' -Pattern 'static ENUMS|const ENUMS' | Select-Object -First 1
if (-not $enumsHit) { throw 'Tabella ENUMS non trovata in crates\forma-builtins\src' }
$enumsRel = $enumsHit.Path.Substring($root.Length + 1)
Insert-Before $enumsRel '    ("edges", "kind", &["any", "convex", "concave"]),' @'
    ("edges", "pos_axis", &["x", "y", "z"]),
'@.TrimEnd()

# ---------------------------------------------------------------- param_effects
Insert-Before 'crates\forma-core\tests\param_effects.rs' @'
    (
        "blend.quality",
'@.TrimEnd() @'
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
'@.TrimEnd()

# ---------------------------------------------------------------- docs/status.md
$stat = 'docs\status.md'
Replace-Once $stat 'Ultimo aggiornamento: 28/11/2026 (M-48e).' 'Ultimo aggiornamento: 28/11/2026 (M-48e, M-44b).'
Replace-Once $stat 'Restano `faces`, `draft`, filtri di posizione per `edges` (`within`/`above`/`below`) | M-33, M-36 |' @'
M-44b fatto: `edges(above:, below:, pos_axis:)` tiene solo gli spigoli interamente compresi fra le due quote lungo `pos_axis` (default z, tolleranza 1e-6 mm); il filtro `pos` e' un campo opzionale di `FEdges`/`FChamfer` (nell'hash solo se presente: gli hash esistenti non cambiano) e vale anche per `fillet(edges:)` e `chamfer(edges:)`; `pos_axis` senza `above`/`below` = `E5313`, `above > below` = `E5332`, asse sconosciuto = `E4013`; test `m44b_*` in `crates/forma-core/tests/m44b_filters.rs`, casi `param_effects`, ricetta `edges_03_chamfer_top`. Restano `faces`, `draft`, filtro `within` (box) | M-33, M-36 |
'@.TrimEnd()
Insert-Before $stat '- Pulizia: commenti con caratteri corrotti' @'
- M-44b: il filtro di posizione guarda gli estremi del segmento, quindi uno spigolo che attraversa l'intervallo non e' scelto; `edges(...)` in un `fillet(edges:)` con `kind: "both"` usa lo stesso filtro in entrambi i passi.
'@.TrimEnd()

# ---------------------------------------------------------------- nuovi file
$newFiles = [ordered]@{}

$newFiles['crates\forma-core\tests\m44b_filters.rs'] = @'
//! M-44b: filtri di posizione (`above`, `below`, `pos_axis`) per `edges`.

use forma_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("forma 1.2;\npart P() {{\n{body}\n}}\n");
    build_source("m44b.forma", &src, &BuildOptions::default())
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
fn m44b_above_and_below_select_fewer_edges() {
    ok(r#"
    let b = box([10mm, 10mm, 10mm], align: "center");
    let all = field_to_solid(edges(b, r: 1mm), quality: "draft");
    let top = field_to_solid(edges(b, above: 4mm, r: 1mm), quality: "draft");
    let bottom = field_to_solid(edges(b, below: -4mm, r: 1mm), quality: "draft");
    assert volume(top) > 0mm3, "top edges selected";
    assert volume(top) < volume(all) * 0.6, "top is a subset";
    assert volume(bottom) < volume(all) * 0.6, "bottom is a subset";
    b"#);
}

#[test]
fn m44b_pos_axis_changes_the_selection() {
    ok(r#"
    let b = box([10mm, 10mm, 10mm], align: "center");
    let z = field_to_solid(edges(b, above: 4mm, r: 1mm), quality: "draft");
    let x = field_to_solid(edges(b, above: 4mm, pos_axis: "x", r: 1mm), quality: "draft");
    assert volume(x) > 0mm3, "edges at x = 5 selected";
    assert volume(x) < volume(field_to_solid(edges(b, r: 1mm), quality: "draft")) * 0.6, "subset";
    z"#);
}

#[test]
fn m44b_chamfer_respects_the_filter() {
    ok(r#"
    let b = box([10mm, 10mm, 10mm], align: "center");
    let all = chamfer(b, c: 1mm, quality: "draft");
    let top = chamfer(b, c: 1mm, edges: edges(b, above: 4mm), quality: "draft");
    assert volume(top) < volume(b), "top edges are chamfered";
    assert volume(top) > volume(all), "the other edges are untouched";
    b"#);
}

#[test]
fn m44b_bad_parameters_have_codes() {
    let o = build(
        r#"let f = edges(box([10mm, 10mm, 10mm]), above: 3mm, below: -3mm); box([1mm, 1mm, 1mm])"#,
    );
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o = build(r#"let f = edges(box([10mm, 10mm, 10mm]), pos_axis: "x"); box([1mm, 1mm, 1mm])"#);
    assert!(diags(&o).contains("E5313"), "{}", diags(&o));
    let o = build(
        r#"let f = edges(box([10mm, 10mm, 10mm]), above: 1mm, pos_axis: "w"); box([1mm, 1mm, 1mm])"#,
    );
    assert!(diags(&o).contains("E4013"), "{}", diags(&o));
}
'@

$newFiles['docs\cookbook\edges_03_chamfer_top.forma'] = @'
forma 1.2;
part Top_chamfer() {
    let b = box([20mm, 20mm, 10mm], align: "center");
    chamfer(b, c: 1.5mm, edges: edges(b, above: 4mm), quality: "draft")
}
'@

$newFiles['docs\cookbook\edges_03_chamfer_top.expect'] = "stl: 1`n3mf: 1`n"

foreach ($k in $newFiles.Keys) {
    if (Test-Path (Join-Path $root $k)) { throw "Esiste gia': $k" }
}

# ---------------------------------------------------------------- scrittura finale
foreach ($k in $files.Keys) {
    [System.IO.File]::WriteAllText((Join-Path $root $k), $files[$k], $utf8)
}
foreach ($k in $newFiles.Keys) {
    $txt = ($newFiles[$k] -replace "`r`n", "`n").TrimEnd() + "`n"
    [System.IO.File]::WriteAllText((Join-Path $root $k), $txt, $utf8)
}
Write-Host "OK: modificati $($files.Count) file, creati $($newFiles.Count)" -ForegroundColor Green
$files.Keys | Sort-Object | ForEach-Object { "  M $_" }
$newFiles.Keys | ForEach-Object { "  A $_" }