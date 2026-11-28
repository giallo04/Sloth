# apply_m45a.ps1 - M-45a: mirror/symmetric offset, split, section, hollow(offset, open)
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
function Remove-Regex($rel, $pattern) {
    $t = Get-Text $rel
    $m = [regex]::Matches($t, $pattern)
    if ($m.Count -ne 1) { throw "Pattern trovato $($m.Count) volte in ${rel}: $pattern" }
    $files[$rel] = [regex]::Replace($t, $pattern, '')
}

# ---------------------------------------------------------------- stdlib.rs: mirror/symmetric offset, split, hollow open
$std = 'crates\forma-eval\src\stdlib.rs'

$txt = @'
/// Matrice di specchio attorno al piano `normale . p = offset` (M-45a).
fn mirror_mat(normal: [f64; 3], offset: f64) -> Result<Mat4, &'static str> {
    let m = mat4_mirror(normal)?;
    if offset == 0.0 {
        return Ok(m);
    }
    let len = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    let p = [
        normal[0] / len * offset + 0.0,
        normal[1] / len * offset + 0.0,
        normal[2] / len * offset + 0.0,
    ];
    Ok(Mat4::translation(p[0], p[1], p[2])
        .mul(&m)
        .mul(&Mat4::translation(-p[0] + 0.0, -p[1] + 0.0, -p[2] + 0.0)))
}

'@
Insert-Before $std 'fn req_field(args: &[EvalArg], pos: usize, name: &str) -> Result<forma_ir::NodeId, String> {' $txt.TrimEnd()

$old = @'
        "mirror" => {
            if let Some(id) = get_arg(args, 0, "s").and_then(Value::as_shape2) {
'@
$new = @'
        "mirror" => {
            if let Some(id) = get_arg(args, 0, "s").and_then(Value::as_shape2) {
                if get_arg(args, usize::MAX, "offset").is_some() {
                    return Err(
                        "E5310: `offset` is not supported by `mirror` on `Shape2`; move the shape instead"
                            .into(),
                    );
                }
'@
Replace-Once $std $old $new

$old = @'
            let mat = mat4_mirror(normal).map_err(str::to_string)?;
            let node = ctx.arena.transform(s.node, mat);
'@
$new = @'
            let offset = get_arg(args, usize::MAX, "offset")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let mat = mirror_mat(normal, offset).map_err(str::to_string)?;
            let node = ctx.arena.transform(s.node, mat);
'@
Replace-Once $std $old $new

$old = @'
            let mat = mat4_mirror(normal).map_err(str::to_string)?;
            let refl = ctx.arena.transform(s.node, mat);
'@
$new = @'
            let offset = get_arg(args, usize::MAX, "offset")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            let mat = mirror_mat(normal, offset).map_err(str::to_string)?;
            let refl = ctx.arena.transform(s.node, mat);
'@
Replace-Once $std $old $new

$txt = @'
        "split" => {
            let s = req_solid(args, 0, "s")?;
            let offset = req_f64(args, 1, "offset")?;
            if !offset.is_finite() {
                return Err("E5332: `offset` must be finite".into());
            }
            let axis = match get_arg(args, usize::MAX, "axis")
                .and_then(Value::as_str)
                .unwrap_or("z")
            {
                "x" => 0usize,
                "y" => 1,
                "z" => 2,
                other => {
                    return Err(format!(
                        "E4013: `axis` must be \"x\", \"y\" or \"z\", got `{other}`"
                    ));
                }
            };
            let above = match get_arg(args, usize::MAX, "side")
                .and_then(Value::as_str)
                .unwrap_or("above")
            {
                "above" => true,
                "below" => false,
                other => {
                    return Err(format!(
                        "E4013: `side` must be \"above\" or \"below\", got `{other}`"
                    ));
                }
            };
            let bb = eval_bbox(ctx, s.node)?;
            let (lo, hi) = (bb.min[axis], bb.max[axis]);
            if (above && offset <= lo) || (!above && offset >= hi) {
                return Ok(Value::Solid(s.clone()));
            }
            if (above && offset >= hi) || (!above && offset <= lo) {
                return Err(
                    "E5332: `split` plane lies beyond the solid: nothing remains on that side"
                        .into(),
                );
            }
            let margin = 1.0_f64.max(0.1 * bb.size[0].max(bb.size[1]).max(bb.size[2]));
            let mut lo3 = [bb.min[0] - margin, bb.min[1] - margin, bb.min[2] - margin];
            let mut hi3 = [bb.max[0] + margin, bb.max[1] + margin, bb.max[2] + margin];
            if above {
                lo3[axis] = offset;
            } else {
                hi3[axis] = offset;
            }
            let size = [hi3[0] - lo3[0], hi3[1] - lo3[1], hi3[2] - lo3[2]];
            let center = [
                (lo3[0] + hi3[0]) * 0.5,
                (lo3[1] + hi3[1]) * 0.5,
                (lo3[2] + hi3[2]) * 0.5,
            ];
            let cuboid = ctx.arena.box3(size[0], size[1], size[2], true);
            let cuboid = ctx
                .arena
                .transform(cuboid, Mat4::translation(center[0], center[1], center[2]));
            let node = ctx.arena.intersection(vec![s.node, cuboid]);
            Ok(Value::Solid(SolidVal {
                node,
                role: s.role,
                anchors: s.anchors.clone(),
                print: s.print.clone(),
            }))
        }
'@
Insert-Before $std '        "to_frame" => {' $txt.TrimEnd()

$old = @'
    if let Some(open) = get_arg(args, 2, "open").and_then(Value::as_str)
        && open != "none"
    {
        return Err(
            "E5314: `open` is not supported with method \"offset\"; use method \"bbox\" or drop `open`"
                .into(),
        );
    }
'@
$new = @'
    let open = get_arg(args, 2, "open")
        .and_then(Value::as_str)
        .unwrap_or("none")
        .to_string();
    if !matches!(open.as_str(), "none" | "top" | "bottom") {
        return Err(format!(
            "E4013: `open` must be none, top or bottom, got `{open}`"
        ));
    }
'@
Replace-Once $std $old $new

$old = @'
    let src = source_field(ctx, args)?;
    let f = ctx
        .arena
        .field_shell(src, wall)
        .map_err(|e| format!("E5332: {e}"))?;
'@
$new = @'
    let src = source_field(ctx, args)?;
    let shell = ctx
        .arena
        .field_shell(src, wall)
        .map_err(|e| format!("E5332: {e}"))?;
    let f = if open == "none" {
        shell
    } else {
        // Apertura: via la parte della parete oltre il piano `zmax - wall` (top) o
        // `zmin + wall` (bottom); i lati si accorciano di `wall` rispetto a method "bbox".
        let s = req_solid(args, 0, "s")?;
        let bb = eval_bbox(ctx, s.node)?;
        let (nz, off) = if open == "top" {
            let zc = bb.max[2] - wall;
            if zc <= bb.min[2] {
                return Err("E5314: `wall` is too large to open the shell at the top".into());
            }
            (-1.0, -zc)
        } else {
            let zc = bb.min[2] + wall;
            if zc >= bb.max[2] {
                return Err("E5314: `wall` is too large to open the shell at the bottom".into());
            }
            (1.0, zc)
        };
        let plane = ctx
            .arena
            .field_prim(4, 0, [0.0, 0.0, nz, off, 0.0, 0.0, 0.0])
            .map_err(|e| format!("E5332: {e}"))?;
        fbool(ctx, shell, plane, 1)?
    };
'@
Replace-Once $std $old $new

# ---------------------------------------------------------------- solid_fns.rs: section
$sf = 'crates\forma-eval\src\solid_fns.rs'

$txt = @'
        "section" => eval_section(args, ctx),
'@
Insert-After $sf '        "slice" => return eval_slice_solid(args, ctx),' $txt.TrimEnd()

$old = @'
            FrameVal::WORLD.shift([0.0, 0.0, z])
        }
    };
    let mesh = mesh_of(ctx, s.node)?;
'@
$new = @'
            FrameVal::WORLD.shift([0.0, 0.0, z])
        }
    };
    slice_with_frame(s, frame, ctx)
}

fn slice_with_frame(
    s: &SolidVal,
    frame: FrameVal,
    ctx: &mut EvalContext<'_>,
) -> Result<Value, String> {
    let mesh = mesh_of(ctx, s.node)?;
'@
Replace-Once $sf $old $new

$txt = @'
/// `section(s, offset, axis:)`: sezione `Shape2` del solido col piano `axis = offset` (M-45a).
/// Coordinate 2D: z -> (x, y); x -> (y, z); y -> (z, x).
fn eval_section(args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let s = get_arg(args, 0, "s")
        .and_then(Value::as_solid)
        .ok_or("E4010: `section` expects a `Solid`")?;
    let offset = get_arg(args, 1, "offset")
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite())
        .ok_or("E5313: `section` needs a finite `offset`")?;
    let axis = get_arg(args, usize::MAX, "axis")
        .and_then(Value::as_str)
        .unwrap_or("z");
    let (idx, x, z) = match axis {
        "x" => (0usize, [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]),
        "y" => (1, [0.0, 0.0, 1.0], [0.0, 1.0, 0.0]),
        "z" => (2, [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]),
        other => {
            return Err(format!(
                "E4013: `axis` must be \"x\", \"y\" or \"z\", got `{other}`"
            ));
        }
    };
    let mut origin = [0.0_f64; 3];
    origin[idx] = offset;
    let frame = FrameVal::from_origin_xz(origin, x, z).map_err(str::to_string)?;
    slice_with_frame(s, frame, ctx)
}

'@
Insert-Before $sf "fn slice_solid(s: &SolidVal, args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {" $txt.TrimEnd()

# ---------------------------------------------------------------- registro, ENUMS, docs, resolver, typeck
$reg = 'crates\forma-builtins\src\lib.rs'

$txt = @'
        &[
            Param::req("s", Solid, 0),
            Param::req("normal", Vec3, 1),
            Param::named("offset", Length, "0mm"),
        ],
'@
Replace-Once $reg '        &[Param::req("s", Solid, 0), Param::req("normal", Vec3, 1)],' $txt.TrimEnd()

$old = @'
        "symmetric",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::opt("axis", Str, 1, "\"x\""),
        ],
'@
$new = @'
        "symmetric",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::opt("axis", Str, 1, "\"x\""),
            Param::named("offset", Length, "0mm"),
        ],
'@
Replace-Once $reg $old $new

$old = @'
    m(
        "to_frame",
        "std::ops",
'@
$new = @'
    m(
        "split",
        "std::ops",
        Solid,
        &[
            Param::req("s", Solid, 0),
            Param::req("offset", Length, 1),
            Param::named("axis", Str, "\"z\""),
            Param::named("side", Str, "\"above\""),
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
'@
Insert-Before $reg $old.TrimEnd() $new.TrimEnd()

$enumsHit = Select-String -Path 'crates\forma-builtins\src\*.rs' -Pattern 'static ENUMS|const ENUMS' | Select-Object -First 1
if (-not $enumsHit) { throw 'Tabella ENUMS non trovata in crates\forma-builtins\src' }
$enumsRel = $enumsHit.Path.Substring($root.Length + 1)

$txt = @'
    ("split", "axis", &["x", "y", "z"]),
    ("split", "side", &["above", "below"]),
    ("section", "axis", &["x", "y", "z"]),
'@
Insert-Before $enumsRel '    ("loft", "interp", &["linear", "smooth"]),' $txt.TrimEnd()

$docs = 'crates\forma-builtins\src\docs.rs'
Replace-Once $docs '"Mirror a solid across the plane with the given normal through the origin.",' '"Mirror a solid across the plane with the given normal; the plane goes through the origin unless offset (a distance along the normal) is given. Anchors are mirrored too.",'
Replace-Once $docs '"Union of a solid with its mirror image across the x, y or z plane.",' '"Union of a solid with its mirror image across the x, y or z plane (through the origin, or at distance offset along that axis).",'

$old = @'
    (
        "to_frame",
'@
$new = @'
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
'@
Insert-Before $docs $old.TrimEnd() $new.TrimEnd()

$old = @'
    "mirror",
    "symmetric",
'@
$new = @'
    "split",
    "section",
'@
Insert-After 'crates\forma-resolve\src\builtins.rs' $old.TrimEnd() $new.TrimEnd()

Replace-Once 'crates\forma-typeck\src\lib.rs' '| "hollow" | "standoff" | "rib" => Ty::Solid(SolidRole::Body),' '| "hollow" | "standoff" | "rib" | "split" => Ty::Solid(SolidRole::Body),'

# ---------------------------------------------------------------- param_effects
$old = @'
    (
        "blend.quality",
'@
$new = @'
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
'@
Insert-Before 'crates\forma-core\tests\param_effects.rs' $old.TrimEnd() $new.TrimEnd()

# ---------------------------------------------------------------- test obsoleto
Remove-Regex 'crates\forma-core\tests\m30_derived_fields.rs' '(?s)#\[test\]\r?\nfn hollow_offset_rejects_open\(\) \{.*?\r?\n\}\r?\n'

# ---------------------------------------------------------------- docs/status.md
$stat = 'docs\status.md'
Replace-Once $stat 'Ultimo aggiornamento: 28/11/2026 (M-48e, M-44b).' 'Ultimo aggiornamento: 28/11/2026 (M-48e, M-44b, M-45a).'

$txt = @'
| P1 | WIP: gia' esistevano `mirror` (con rotazione del winding nel kernel), `attach`, `anchor`, `with_anchor`, `slice(s, z/plane)`. M-45a fatto: `mirror(offset:)` e `symmetric(offset:)` (piano non per l'origine; su `Shape2` `E5310`), `split(s, offset, axis:, side:)` (una meta' del solido via intersezione con un parallelepipedo, nessun nodo IR nuovo), `section(s, offset, axis:)` (`Shape2`, stesso codice di `slice` via `slice_with_frame`), `hollow(method: "offset", open: "top"/"bottom")` (semispazio a `zmax - wall` / `zmin + wall`, `E5314` se `wall` e' troppo grande); `ENUMS` per `split`/`section`; test `m45_*` in `crates/forma-core/tests/m45_utils.rs`, casi `param_effects`, ricette `utility_01_split`, `utility_02_open_vessel`. `align` non e' una funzione (e' il parametro dei solidi): fuori scope. Restano `minkowski`, `wrap` (M-32), selettore `faces` (M-44) | M-07, M-44 |
'@
Replace-Once $stat '| P1 | TODO | M-07, M-44 |' $txt.TrimEnd()

$txt = @'
- M-45a: `hollow(method: "offset", open:)` accorcia i lati di `wall` rispetto a method "bbox"; il `help` di `E5314` descrive ancora il vecchio divieto (ora scatta solo se `wall` e' troppo grande). `split` non aggiorna le ancore. `mirror`/`symmetric` con `offset` e `section` su x/y non verificano a mano le ancore specchiate (`FrameVal::transform` con determinante negativo).
'@
Insert-Before $stat '- Pulizia: commenti con caratteri corrotti' $txt.TrimEnd()

# ---------------------------------------------------------------- nuovi file
$newFiles = [ordered]@{}

$newFiles['crates\forma-core\tests\m45_utils.rs'] = @'
//! M-45a: `mirror`/`symmetric` con `offset`, `split`, `section`, `hollow(open:)` con offset.

use forma_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("forma 1.2;\npart P() {{\n{body}\n}}\n");
    build_source("m45.forma", &src, &BuildOptions::default())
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
fn m45_mirror_offset_moves_the_plane() {
    ok(r#"
    let b = move(box(5mm, align: "center"), by: [10mm, 0mm, 0mm]);
    let onto_itself = mirror(b, [1, 0, 0], offset: 10mm);
    let away = mirror(b, [1, 0, 0]);
    assert overlap_volume(b, onto_itself) > volume(b) * 0.99, "plane through the box centre";
    assert overlap_volume(b, away) < volume(b) * 0.01, "plane through the origin";
    b"#);
}

#[test]
fn m45_symmetric_offset_builds_a_pair() {
    ok(r#"
    let b = move(box(5mm, align: "center"), by: [10mm, 0mm, 0mm]);
    let pair = symmetric(b, axis: "x", offset: 15mm);
    assert volume(pair) > volume(b) * 1.99, "two copies";
    assert volume(pair) < volume(b) * 2.01, "no more than two";
    b"#);
}

#[test]
fn m45_split_halves_add_up() {
    ok(r#"
    let b = box([10mm, 20mm, 30mm], align: "center");
    let up = split(b, 5mm, side: "above");
    let down = split(b, 5mm, side: "below");
    assert volume(up) > volume(b) * 0.30, "upper third";
    assert volume(up) < volume(b) * 0.37, "upper third";
    assert volume(up) + volume(down) > volume(b) * 0.99, "halves add up";
    assert volume(up) + volume(down) < volume(b) * 1.01, "halves add up";
    let x = split(b, 2mm, axis: "x");
    assert volume(x) > volume(b) * 0.75, "x split keeps 8 of 10";
    assert volume(x) < volume(b) * 0.85, "x split keeps 8 of 10";
    b"#);
}

#[test]
fn m45_split_outside_the_solid() {
    ok(r#"
    let b = box(10mm, align: "center");
    let all = split(b, -20mm);
    assert volume(all) == volume(b), "plane below the solid keeps all of it";
    b"#);
    let o = build(r#"split(box(10mm, align: "center"), 20mm)"#);
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o = build(r#"split(box(10mm, align: "center"), 1mm, side: "left")"#);
    assert!(diags(&o).contains("E4013"), "{}", diags(&o));
}

#[test]
fn m45_section_areas_follow_the_axis() {
    ok(r#"
    let b = box([10mm, 20mm, 30mm], align: "center");
    assert area(section(b, 0mm)) > 190mm2, "z section is 10 x 20";
    assert area(section(b, 0mm)) < 210mm2, "z section is 10 x 20";
    assert area(section(b, 0mm, axis: "x")) > 590mm2, "x section is 20 x 30";
    assert area(section(b, 0mm, axis: "x")) < 610mm2, "x section is 20 x 30";
    assert area(section(b, 0mm, axis: "y")) > 290mm2, "y section is 10 x 30";
    assert area(section(b, 0mm, axis: "y")) < 310mm2, "y section is 10 x 30";
    b"#);
}

#[test]
fn m45_hollow_offset_can_be_opened() {
    ok(r#"
    let s = sphere(d: 20mm);
    let closed = hollow(s, 2mm, method: "offset", quality: "draft");
    let top = hollow(s, 2mm, open: "top", method: "offset", quality: "draft");
    let bottom = hollow(s, 2mm, open: "bottom", method: "offset", quality: "draft");
    assert volume(top) < volume(closed), "the top cap is removed";
    assert volume(bottom) < volume(closed), "the bottom cap is removed";
    s"#);
    let o = build(
        r#"hollow(sphere(d: 10mm), 12mm, open: "top", method: "offset", quality: "draft")"#,
    );
    assert!(diags(&o).contains("E5314"), "{}", diags(&o));
    let o = build(
        r#"hollow(sphere(d: 10mm), 1mm, open: "left", method: "offset", quality: "draft")"#,
    );
    assert!(diags(&o).contains("E4013"), "{}", diags(&o));
}
'@

$newFiles['docs\cookbook\utility_01_split.forma'] = @'
forma 1.2;
part Half_block() {
    let b = box([30mm, 20mm, 12mm], align: "center");
    split(b, 2mm, side: "above")
}
'@
$newFiles['docs\cookbook\utility_01_split.expect'] = "stl: 1`n3mf: 1`n"

$newFiles['docs\cookbook\utility_02_open_vessel.forma'] = @'
forma 1.2;
part Bowl() {
    hollow(sphere(d: 30mm), 2mm, open: "top", method: "offset", quality: "draft")
}
'@
$newFiles['docs\cookbook\utility_02_open_vessel.expect'] = "stl: 1`n3mf: 1`n"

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