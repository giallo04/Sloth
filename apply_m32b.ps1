$ErrorActionPreference = 'Stop'
$root = (Get-Location).Path
if (-not (Test-Path (Join-Path $root 'docs\STATUS.md'))) { throw 'Esegui dalla root del repo.' }
$utf8 = New-Object System.Text.UTF8Encoding($false)
$files = @{}

function Get-Text([string]$rel) {
  if (-not $files.ContainsKey($rel)) {
    $p = Join-Path $root $rel
    if (-not (Test-Path $p)) { throw "File mancante: $rel" }
    $files[$rel] = ([IO.File]::ReadAllText($p, $utf8)) -replace "`r`n", "`n"
  }
  return $files[$rel]
}
function Edit-Once([string]$rel, [string]$old, [string]$new) {
  $t = Get-Text $rel
  $old = $old -replace "`r`n", "`n"; $new = $new -replace "`r`n", "`n"
  $i = $t.IndexOf($old, [StringComparison]::Ordinal)
  $head = $old.Substring(0, [Math]::Min(80, $old.Length))
  if ($i -lt 0) { throw "Pattern non trovato in ${rel}: $head" }
  if ($t.IndexOf($old, $i + 1, [StringComparison]::Ordinal) -ge 0) { throw "Pattern non unico in ${rel}: $head" }
  $files[$rel] = $t.Substring(0, $i) + $new + $t.Substring($i + $old.Length)
}
function Edit-Regex([string]$rel, [string]$pat, [string]$new) {
  $t = Get-Text $rel
  $new = $new -replace "`r`n", "`n"
  $ms = [regex]::Matches($t, $pat)
  if ($ms.Count -ne 1) { throw "Regex con $($ms.Count) corrispondenze (attesa 1) in ${rel}: $pat" }
  $m = $ms[0]
  $files[$rel] = $t.Substring(0, $m.Index) + $new + $t.Substring($m.Index + $m.Length)
}
function Ins-After([string]$rel, [string]$anchor, [string]$text) { Edit-Once $rel $anchor ($anchor + $text) }
function New-File([string]$rel, [string]$text) { $files[$rel] = ($text -replace "`r`n", "`n") }

# ---------- 1. IR: kind 4 (shear) e 5 (wave) ----------
$ir = 'crates\forma-ir\src\lib.rs'
Edit-Regex $ir 'if kind > 3 \{(\s*)return Err\("unknown warp kind"\);' 'if kind > 5 {$1return Err("unknown warp kind");'
Edit-Regex $ir 'if kind == 2 && axis == axis2 \{' 'if matches!(kind, 2 | 4 | 5) && axis == axis2 {'
Edit-Regex $ir 'let axis2 = if kind == 2 \{ axis2 \} else \{ 0 \};' 'let axis2 = if matches!(kind, 2 | 4 | 5) { axis2 } else { 0 };'
Edit-Regex $ir 'let c = if kind == 3 \{ c \+ 0\.0 \} else \{ 0\.0 \};' 'let c = if matches!(kind, 3 | 5) { c + 0.0 } else { 0.0 };'

# ---------- 2. Kernel ----------
$kf = 'crates\forma-kernel\src\field.rs'
Edit-Regex $kf '\*kind <= 3\s*&&\s*\*axis <= 2\s*&&\s*\*axis2 <= 2' '*kind <= 5 && *axis <= 2 && *axis2 <= 2'
Edit-Regex $kf '_ => child\.eval\(p\) - k \* \(p\[a\] - c\),' @'
4 => {
            let b = axis2 as usize;
            let mut q = p;
            q[b] = p[b] - k * p[a];
            child.eval(q)
        }
        5 => {
            let b = axis2 as usize;
            let mut q = p;
            q[b] = p[b] - k * libm::sin(std::f64::consts::TAU * p[a] / c);
            child.eval(q)
        }
        _ => child.eval(p) - k * (p[a] - c),
'@.TrimEnd("`n")
Edit-Regex $kf '_ => \{\s*return Err\(KernelError::InvalidDimensions\("unknown warp kind"\)\);\s*\}' @'
4 | 5 => {
            let b = axis2 as usize;
            if b == a || b > 2 {
                return Err(KernelError::InvalidDimensions(
                    "shear/wave: `along` must differ from `axis`",
                ));
            }
            if kind == 4 {
                let (m0, m1) = (k * lo[a], k * hi[a]);
                nlo[b] = lo[b] + m0.min(m1);
                nhi[b] = hi[b] + m0.max(m1);
            } else {
                let amp = k.abs();
                nlo[b] = lo[b] - amp;
                nhi[b] = hi[b] + amp;
            }
        }
        _ => {
            return Err(KernelError::InvalidDimensions("unknown warp kind"));
        }
'@.TrimEnd("`n")

# ---------- 3. Evaluator: warp_call con center, shear, wave ----------
$ev = 'crates\forma-eval\src\stdlib.rs'
$newWarp = @'
fn warp_over(args: &[EvalArg]) -> Result<f64, String> {
    let over = req_f64(args, 2, "over")?;
    if !(over.is_finite() && over > 0.0) {
        return Err("E5332: `over` must be finite and > 0".into());
    }
    Ok(over)
}

/// Centro del warp (M-32b): `center: [x, y, z]` oppure `center: "auto"` (centro del bbox).
fn warp_center(
    args: &[EvalArg],
    ctx: &mut EvalContext<'_>,
    src: forma_ir::NodeId,
) -> Result<Option<[f64; 3]>, String> {
    let Some(v) = get_arg(args, usize::MAX, "center") else {
        return Ok(None);
    };
    if let Some(s) = v.as_str() {
        if s != "auto" {
            return Err(format!(
                "E4013: `center` must be \"auto\" or a Vec3, got `{s}`"
            ));
        }
        let (lo, hi) = forma_kernel::field::field_extent(ctx.arena, src)
            .map_err(|e| format!("E5332: {e}"))?;
        let c: [f64; 3] = std::array::from_fn(|i| 0.5 * (lo[i] + hi[i]));
        return Ok(Some(c));
    }
    match v.as_vec3() {
        Some(c) => Ok(Some(c)),
        None => Err("E4010: `center` expects a Vec3 or \"auto\"".into()),
    }
}

/// `twist`, `taper`, `bend`, `draft`, `shear`, `wave` su un `Solid` e le versioni `f_*` su un
/// `Field` (M-32, M-32b, M-44e).
fn warp_call(name: &str, args: &[EvalArg], ctx: &mut EvalContext<'_>) -> Result<Value, String> {
    let on_field = name.starts_with("f_");
    let base = name.strip_prefix("f_").unwrap_or(name);
    let src0 = if on_field {
        req_field(args, 0, "field")?
    } else {
        source_field(ctx, args)?
    };
    let center = warp_center(args, ctx, src0)?;
    let cv = center.unwrap_or([0.0; 3]);
    let src = if center.is_some() {
        ctx.arena
            .field_translate(src0, [-cv[0], -cv[1], -cv[2]])
            .map_err(|e| format!("E5332: {e}"))?
    } else {
        src0
    };
    let axis = axis_named(args, "axis", 2)?;
    let other: u8 = if axis == 0 { 1 } else { 0 };
    let (kind, k, c, axis2): (u8, f64, f64, u8) = match base {
        "twist" => {
            let angle = req_f64(args, 1, "angle")?;
            let over = warp_over(args)?;
            if !angle.is_finite() {
                return Err("E5332: `angle` must be finite".into());
            }
            (0, angle / over, 0.0, 0)
        }
        "taper" => {
            let scale_end = req_f64(args, 1, "scale_end")?;
            let over = warp_over(args)?;
            if !(scale_end.is_finite() && scale_end > 0.0) {
                return Err("E5332: `scale_end` must be finite and > 0".into());
            }
            (1, (scale_end - 1.0) / over, 0.0, 0)
        }
        "bend" => {
            let angle = req_f64(args, 1, "angle")?;
            let over = warp_over(args)?;
            if !angle.is_finite() {
                return Err("E5332: `angle` must be finite".into());
            }
            let axis2 = axis_named(args, "toward", other)?;
            if axis2 == axis {
                return Err("E5332: `toward` must differ from `axis`".into());
            }
            (2, angle / over, 0.0, axis2)
        }
        "shear" => {
            let angle = req_f64(args, 1, "angle")?;
            if !(angle.is_finite() && angle.abs() < 1.39) {
                return Err("E5332: `angle` must be finite and within +-79deg".into());
            }
            let along = axis_named(args, "along", other)?;
            if along == axis {
                return Err("E5332: `along` must differ from `axis`".into());
            }
            (4, libm::tan(angle), 0.0, along)
        }
        "wave" => {
            let amp = req_f64(args, 1, "amp")?;
            let period = req_f64(args, 2, "period")?;
            if !(amp.is_finite() && period.is_finite() && period > 0.0) {
                return Err("E5332: `amp` must be finite and `period` > 0".into());
            }
            let along = axis_named(args, "along", other)?;
            if along == axis {
                return Err("E5332: `along` must differ from `axis`".into());
            }
            (5, amp, period, along)
        }
        "draft" => {
            let angle = req_f64(args, 1, "angle")?;
            if !(angle.is_finite() && angle.abs() < 1.39) {
                return Err("E5332: `angle` must be finite and within +-79deg".into());
            }
            let pivot = match get_arg(args, usize::MAX, "pivot").and_then(Value::as_f64) {
                Some(v) => v,
                None => {
                    let (lo, _) = forma_kernel::field::field_extent(ctx.arena, src0)
                        .map_err(|e| format!("E5332: {e}"))?;
                    lo[axis as usize]
                }
            };
            (3, libm::tan(angle), pivot - cv[axis as usize], 0)
        }
        other => return Err(format!("E4010: unknown warp `{other}`")),
    };
    let mut id = ctx
        .arena
        .field_warp(src, kind, axis, axis2, k, c)
        .map_err(|e| format!("E5332: {e}"))?;
    if center.is_some() {
        id = ctx
            .arena
            .field_translate(id, cv)
            .map_err(|e| format!("E5332: {e}"))?;
    }
    if on_field {
        return Ok(Value::Field(id));
    }
    let (quality, explicit) = grid_args(args);
    resolve_field_solid(ctx, id, quality, explicit)
}

'@
Edit-Regex $ev '(?s)fn warp_over\(.*?(?=fn displace_solid\()' $newWarp
Edit-Regex $ev '"twist"\s*\|\s*"taper"\s*\|\s*"bend"\s*\|\s*"draft"\s*\|\s*"f_twist"\s*\|\s*"f_taper"\s*\|\s*"f_bend"' '"twist" | "taper" | "bend" | "draft" | "shear" | "wave" | "f_twist" | "f_taper" | "f_bend" | "f_shear" | "f_wave"'

# ---------- 4. Registro e docs: rigenero i blocchi di M-32a ----------
function RegEntry([string]$name, [string]$ret, [string[]]$params) {
  $body = ($params | ForEach-Object { "            $_`n" }) -join ''
  return "    m(`n        `"$name`",`n        `"std::ops`",`n        Kind::$ret,`n        &[`n$body        ],`n    ),`n"
}
$S_ = 'Param::req("s", Kind::Solid, 0),'
$F_ = 'Param::req("field", Kind::Field, 0),'
$angle = 'Param::req("angle", Kind::Angle, 1),'
$over = 'Param::req("over", Kind::Length, 2),'
$ax = 'Param::named("axis", Kind::Str, "\"z\""),'
$cen = 'Param::named("center", Kind::Any, "(origin)"),'
$q = 'Param::named("quality", Kind::Str, "\"normal\""),'
$cl = 'Param::named("cell", Kind::Length, "(from quality)"),'
$tow = 'Param::named("toward", Kind::Str, "\"x\" (\"y\" if axis is x)"),'
$alo = 'Param::named("along", Kind::Str, "\"x\" (\"y\" if axis is x)"),'
$scl = 'Param::req("scale_end", Kind::Any, 1),'
$amp = 'Param::req("amp", Kind::Length, 1),'
$per = 'Param::req("period", Kind::Length, 2),'
$piv = 'Param::named("pivot", Kind::Length, "(lowest point along axis)"),'
$reg = ''
$reg += RegEntry 'twist' 'Solid' @($S_, $angle, $over, $ax, $cen, $q, $cl)
$reg += RegEntry 'taper' 'Solid' @($S_, $scl, $over, $ax, $cen, $q, $cl)
$reg += RegEntry 'bend' 'Solid' @($S_, $angle, $over, $ax, $tow, $cen, $q, $cl)
$reg += RegEntry 'draft' 'Solid' @($S_, $angle, $ax, $piv, $q, $cl)
$reg += RegEntry 'shear' 'Solid' @($S_, $angle, $ax, $alo, $cen, $q, $cl)
$reg += RegEntry 'wave' 'Solid' @($S_, $amp, $per, $ax, $alo, $cen, $q, $cl)
$reg += RegEntry 'f_twist' 'Field' @($F_, $angle, $over, $ax, $cen)
$reg += RegEntry 'f_taper' 'Field' @($F_, $scl, $over, $ax, $cen)
$reg += RegEntry 'f_bend' 'Field' @($F_, $angle, $over, $ax, $tow, $cen)
$reg += RegEntry 'f_shear' 'Field' @($F_, $angle, $ax, $alo, $cen)
$reg += RegEntry 'f_wave' 'Field' @($F_, $amp, $per, $ax, $alo, $cen)
Edit-Regex 'crates\forma-builtins\src\lib.rs' '(?s)    m\(\s*"twist",.*?(?=    m\(\s*"field_union",)' $reg

Ins-After 'crates\forma-builtins\src\lib.rs' '    ("f_bend", "toward", &["x", "y", "z"]),
' @'
    ("shear", "axis", &["x", "y", "z"]),
    ("shear", "along", &["x", "y", "z"]),
    ("wave", "axis", &["x", "y", "z"]),
    ("wave", "along", &["x", "y", "z"]),
    ("f_shear", "axis", &["x", "y", "z"]),
    ("f_shear", "along", &["x", "y", "z"]),
    ("f_wave", "axis", &["x", "y", "z"]),
    ("f_wave", "along", &["x", "y", "z"]),
'@

function DocEntry([string]$name, [string]$text, [string]$ex) {
  return "    (`n        `"$name`",`n        `"$text`",`n        r#`"$ex`"#,`n    ),`n"
}
$cdoc = 'center is a Vec3 or the text auto (bounding-box centre); the default is the origin.'
$gq = 'Grid-limited: quality (draft|normal|fine) or cell, never both.'
$docs = ''
$docs += DocEntry 'twist' "Twists a solid about an axis: the cross-section rotates by angle for every over of length along axis (default z), measured from the centre. $cdoc $gq" 'twist(box([6mm, 6mm, 20mm]), angle: 90deg, over: 20mm, center: [3mm, 3mm, 0mm], quality: "draft")'
$docs += DocEntry 'taper' "Scales the cross-section linearly along axis (default z): scale 1 at the centre, scale_end (> 0, a plain number) at distance over. $cdoc $gq" 'taper(box([10mm, 10mm, 20mm]), scale_end: 0.5, over: 20mm, center: [5mm, 5mm, 0mm], quality: "draft")'
$docs += DocEntry 'bend' "Bends a solid along axis (default z) into an arc of angle per over of length, curving toward the toward axis (default x, or y when axis is x). The arc centre is at distance over/angle; the solid must stay inside it (E5332 otherwise). $cdoc $gq" 'bend(box([6mm, 6mm, 20mm]), angle: 45deg, over: 20mm, quality: "draft")'
$docs += DocEntry 'draft' "Draft angle on the walls: offsets the surface by tan(angle) * (t - pivot) along axis (default z), so vertical walls lean by angle. pivot defaults to the lowest point of the solid; abs(angle) < 79deg. $gq" 'draft(box([10mm, 10mm, 10mm]), angle: 5deg, quality: "draft")'
$docs += DocEntry 'shear' "Shears a solid: points move along the along axis by tan(angle) per unit of the axis coordinate (default axis z, along x), zero at the centre. Volume is preserved. $cdoc $gq" 'shear(box([10mm, 10mm, 20mm]), angle: 20deg, quality: "draft")'
$docs += DocEntry 'wave' "Ripples a solid: points move along the along axis by amp * sin(2 pi t / period), with t the coordinate along axis (default z, along x) measured from the centre. $cdoc $gq" 'wave(box([6mm, 6mm, 30mm]), amp: 1mm, period: 10mm, quality: "draft")'
$docs += DocEntry 'f_twist' 'Field version of twist. Valid for sign and meshing, not an exact distance.' 'field_to_solid(f_twist(field_box([6mm, 4mm, 20mm]), angle: 90deg, over: 20mm), quality: "draft")'
$docs += DocEntry 'f_taper' 'Field version of taper.' 'field_to_solid(f_taper(field_box([10mm, 10mm, 20mm]), scale_end: 0.5, over: 20mm), quality: "draft")'
$docs += DocEntry 'f_bend' 'Field version of bend.' 'field_to_solid(f_bend(field_box([6mm, 6mm, 20mm]), angle: 45deg, over: 20mm), quality: "draft")'
$docs += DocEntry 'f_shear' 'Field version of shear.' 'field_to_solid(f_shear(field_box([10mm, 10mm, 20mm]), angle: 20deg), quality: "draft")'
$docs += DocEntry 'f_wave' 'Field version of wave.' 'field_to_solid(f_wave(field_box([6mm, 6mm, 30mm]), amp: 1mm, period: 10mm), quality: "draft")'
Edit-Regex 'crates\forma-builtins\src\docs.rs' '(?s)    \(\s*"twist",.*?(?=    \(\s*"field_union",)' $docs

# ---------- 5. Resolver e typeck ----------
Edit-Once 'crates\forma-resolve\src\builtins.rs' '    "bend",
    "draft",
' '    "bend",
    "draft",
    "shear",
    "wave",
    "f_shear",
    "f_wave",
'
Edit-Regex 'crates\forma-typeck\src\lib.rs' '\|\s*"f_bend"' '| "f_bend"
            | "f_shear"
            | "f_wave"'
Edit-Regex 'crates\forma-typeck\src\lib.rs' '"twist"\s*\|\s*"taper"\s*\|\s*"bend"\s*\|\s*"draft"' '"twist" | "taper" | "bend" | "draft" | "shear" | "wave"'

# ---------- 6. param_effects ----------
$B = 'box([6mm, 4mm, 20mm])'
$FB = 'field_box([6mm, 4mm, 20mm])'
$cases = @"
    (
        "twist.center",
        r#"twist($B, angle: 90deg, over: 20mm, quality: "draft")"#,
        r#"twist($B, angle: 90deg, over: 20mm, center: [3mm, 2mm, 0mm], quality: "draft")"#,
    ),
    (
        "taper.center",
        r#"taper($B, scale_end: 0.5, over: 20mm, quality: "draft")"#,
        r#"taper($B, scale_end: 0.5, over: 20mm, center: [3mm, 2mm, 0mm], quality: "draft")"#,
    ),
    (
        "bend.center",
        r#"bend($B, angle: 60deg, over: 20mm, quality: "draft")"#,
        r#"bend($B, angle: 60deg, over: 20mm, center: [0mm, 0mm, 10mm], quality: "draft")"#,
    ),
    (
        "shear.axis",
        r#"shear($B, angle: 20deg, quality: "draft")"#,
        r#"shear($B, angle: 20deg, axis: "x", quality: "draft")"#,
    ),
    (
        "shear.along",
        r#"shear($B, angle: 20deg, quality: "draft")"#,
        r#"shear($B, angle: 20deg, along: "y", quality: "draft")"#,
    ),
    (
        "shear.center",
        r#"shear($B, angle: 20deg, quality: "draft")"#,
        r#"shear($B, angle: 20deg, center: [0mm, 0mm, 10mm], quality: "draft")"#,
    ),
    (
        "shear.quality",
        r#"shear($B, angle: 20deg)"#,
        r#"shear($B, angle: 20deg, quality: "draft")"#,
    ),
    (
        "shear.cell",
        r#"shear($B, angle: 20deg)"#,
        r#"shear($B, angle: 20deg, cell: 0.5mm)"#,
    ),
    (
        "wave.axis",
        r#"wave($B, amp: 1mm, period: 10mm, quality: "draft")"#,
        r#"wave($B, amp: 1mm, period: 10mm, axis: "x", quality: "draft")"#,
    ),
    (
        "wave.along",
        r#"wave($B, amp: 1mm, period: 10mm, quality: "draft")"#,
        r#"wave($B, amp: 1mm, period: 10mm, along: "y", quality: "draft")"#,
    ),
    (
        "wave.center",
        r#"wave($B, amp: 1mm, period: 10mm, quality: "draft")"#,
        r#"wave($B, amp: 1mm, period: 10mm, center: [0mm, 0mm, 2mm], quality: "draft")"#,
    ),
    (
        "wave.quality",
        r#"wave($B, amp: 1mm, period: 10mm)"#,
        r#"wave($B, amp: 1mm, period: 10mm, quality: "draft")"#,
    ),
    (
        "wave.cell",
        r#"wave($B, amp: 1mm, period: 10mm)"#,
        r#"wave($B, amp: 1mm, period: 10mm, cell: 0.5mm)"#,
    ),
    (
        "f_twist.center",
        r#"field_to_solid(f_twist($FB, angle: 90deg, over: 20mm), quality: "draft")"#,
        r#"field_to_solid(f_twist($FB, angle: 90deg, over: 20mm, center: [3mm, 2mm, 0mm]), quality: "draft")"#,
    ),
    (
        "f_taper.center",
        r#"field_to_solid(f_taper($FB, scale_end: 0.5, over: 20mm), quality: "draft")"#,
        r#"field_to_solid(f_taper($FB, scale_end: 0.5, over: 20mm, center: [3mm, 2mm, 0mm]), quality: "draft")"#,
    ),
    (
        "f_bend.center",
        r#"field_to_solid(f_bend($FB, angle: 60deg, over: 20mm), quality: "draft")"#,
        r#"field_to_solid(f_bend($FB, angle: 60deg, over: 20mm, center: [0mm, 0mm, 10mm]), quality: "draft")"#,
    ),
    (
        "f_shear.axis",
        r#"field_to_solid(f_shear($FB, angle: 20deg), quality: "draft")"#,
        r#"field_to_solid(f_shear($FB, angle: 20deg, axis: "x"), quality: "draft")"#,
    ),
    (
        "f_shear.along",
        r#"field_to_solid(f_shear($FB, angle: 20deg), quality: "draft")"#,
        r#"field_to_solid(f_shear($FB, angle: 20deg, along: "y"), quality: "draft")"#,
    ),
    (
        "f_shear.center",
        r#"field_to_solid(f_shear($FB, angle: 20deg), quality: "draft")"#,
        r#"field_to_solid(f_shear($FB, angle: 20deg, center: [0mm, 0mm, 10mm]), quality: "draft")"#,
    ),
    (
        "f_wave.axis",
        r#"field_to_solid(f_wave($FB, amp: 1mm, period: 10mm), quality: "draft")"#,
        r#"field_to_solid(f_wave($FB, amp: 1mm, period: 10mm, axis: "x"), quality: "draft")"#,
    ),
    (
        "f_wave.along",
        r#"field_to_solid(f_wave($FB, amp: 1mm, period: 10mm), quality: "draft")"#,
        r#"field_to_solid(f_wave($FB, amp: 1mm, period: 10mm, along: "y"), quality: "draft")"#,
    ),
    (
        "f_wave.center",
        r#"field_to_solid(f_wave($FB, amp: 1mm, period: 10mm), quality: "draft")"#,
        r#"field_to_solid(f_wave($FB, amp: 1mm, period: 10mm, center: [0mm, 0mm, 2mm]), quality: "draft")"#,
    ),
"@
Ins-After 'crates\forma-core\tests\param_effects.rs' "const CASES: &[(&str, &str, &str)] = &[`n" ($cases + "`n")

New-File 'crates\forma-core\tests\m32b_warp.rs' @'
//! M-32b: `center:` dei warp, `shear` e `wave`.

use forma_core::{BuildOptions, BuildOutput, build_source};

fn build(body: &str) -> BuildOutput {
    let src = format!("forma 1.2;\npart P() {{\n{body}\n}}\n");
    build_source("m32b.forma", &src, &BuildOptions::default())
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
fn m32b_twist_center_keeps_the_volume() {
    ok(r#"
    let b = box([6mm, 4mm, 20mm]);
    let plain = b;
    let tw = twist(b, angle: 90deg, over: 20mm, center: [3mm, 2mm, 0mm]);
    let au = twist(b, angle: 90deg, over: 20mm, center: "auto");
    assert volume(tw) > volume(plain) * 0.9, "twist keeps the volume";
    assert volume(tw) < volume(plain) * 1.1, "twist adds no volume";
    assert volume(au) > volume(plain) * 0.9, "auto centre keeps the volume";
    assert volume(au) < volume(plain) * 1.1, "auto centre adds no volume";
    tw"#);
}

#[test]
fn m32b_shear_and_wave_keep_the_volume() {
    ok(r#"
    let b = box([10mm, 10mm, 20mm]);
    let sh = shear(b, angle: 20deg);
    let wv = wave(b, amp: 1mm, period: 10mm);
    assert volume(sh) > volume(b) * 0.9, "shear keeps the volume";
    assert volume(sh) < volume(b) * 1.1, "shear keeps the volume";
    assert volume(wv) > volume(b) * 0.9, "wave keeps the volume";
    assert volume(wv) < volume(b) * 1.1, "wave keeps the volume";
    sh"#);
}

#[test]
fn m32b_field_versions_compile() {
    ok(r#"
    let f = field_box([10mm, 10mm, 20mm]);
    let a = field_to_solid(f_shear(f, angle: 15deg, center: "auto"), quality: "draft");
    let b = field_to_solid(f_wave(f, amp: 1mm, period: 8mm, along: "y"), quality: "draft");
    a"#);
}

#[test]
fn m32b_bad_arguments_have_codes() {
    let b = "box([6mm, 4mm, 20mm])";
    let o = build(&format!(
        r#"twist({b}, angle: 90deg, over: 20mm, center: "middle")"#
    ));
    assert!(diags(&o).contains("E4013"), "{}", diags(&o));
    let o = build(&format!(r#"wave({b}, amp: 1mm, period: 0mm)"#));
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o = build(&format!(r#"shear({b}, angle: 20deg, axis: "z", along: "z")"#));
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o = build(&format!(r#"shear({b}, angle: 85deg)"#));
    assert!(diags(&o).contains("E5332"), "{}", diags(&o));
    let o = build(&format!(r#"wave({b}, amp: 1mm, period: 10mm, along: "w")"#));
    assert!(diags(&o).contains("E4013"), "{}", diags(&o));
}
'@

# ---------- 7. Cookbook ----------
$exp = "stl: 1`n3mf: 1`n"
New-File 'docs\cookbook\warp_05_shear.forma' @'
forma 1.2;
part Sheared_block() {
    shear(box([10mm, 10mm, 20mm]), angle: 20deg, quality: "draft")
}
'@
New-File 'docs\cookbook\warp_05_shear.expect' $exp
New-File 'docs\cookbook\warp_06_wave.forma' @'
forma 1.2;
part Wavy_bar() {
    wave(box([6mm, 6mm, 30mm]), amp: 1.5mm, period: 10mm, quality: "draft")
}
'@
New-File 'docs\cookbook\warp_06_wave.expect' $exp
New-File 'docs\cookbook\warp_07_twist_center.forma' @'
forma 1.2;
part Twisted_in_place() {
    twist(box([8mm, 8mm, 30mm]), angle: 90deg, over: 30mm, center: "auto", quality: "draft")
}
'@
New-File 'docs\cookbook\warp_07_twist_center.expect' $exp

# ---------- 8. docs/STATUS.md ----------
$S = 'docs\STATUS.md'
Edit-Once $S 'Restano FFD e `warp` generico | M-30, M-31 |' 'M-32b fatto: `center:` (Vec3 o `"auto"` = centro del bbox) per `twist`/`taper`/`bend`/`shear`/`wave` e le versioni `f_*` (`FTranslate(-c)`, warp, `FTranslate(+c)` nell''evaluator: hash dei nodi esistenti invariati; `draft` non lo ha perche'' e'' un offset isotropo e basta `pivot`), `shear(s, angle, axis:, along:)` (kind 4, `k = tan(angle)`, limite 79deg, volume conservato) e `wave(s, amp, period, axis:, along:)` (kind 5, `k` = ampiezza, `c` = periodo, bound allargato di `amp`) con `f_shear`/`f_wave`; test `m32b_*` in `crates/forma-core/tests/m32b_warp.rs`, casi `param_effects`, ricette `warp_05..07`. Restano FFD e `warp` generico | M-30, M-31 |'
Edit-Once $S '(spostare il solido prima del warp, non c''e'' centro automatico)' '(per un altro centro usare `center:`; di default e'' l''origine)'

foreach ($k in $files.Keys) { [IO.File]::WriteAllText((Join-Path $root $k), $files[$k], $utf8) }
Write-Host "Scritti $($files.Count) file."

# ---------- gate ----------
$ErrorActionPreference = 'Continue'
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings *> clippy_out.txt
$clippy = $LASTEXITCODE
if ($clippy -ne 0) { Get-Content clippy_out.txt | Select-Object -Last 60; throw 'clippy fallito (log in clippy_out.txt)' }
cargo test --workspace --no-fail-fast *> test_out.txt
"exit code test: $LASTEXITCODE"
Select-String -Path test_out.txt -Pattern 'FAILED|panicked|^error' | Select-Object -First 40
Select-String -Path test_out.txt -Pattern 'test result' | ForEach-Object { $_.Line } | Group-Object | Select-Object Count, Name