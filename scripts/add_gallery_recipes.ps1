<#
.SYNOPSIS
  Writes three gallery recipes into docs/cookbook and optionally checks and builds them:
    gallery_mechanical_enclosure.sloth  Raspberry Pi 4 case (base + lid laid out for printing)
    gallery_organic_blend.sloth         desk organizer: twisted pen cup on a tray, multi-color
    gallery_low_poly_penguin.sloth       multi-color low-poly king penguin
.PARAMETER Force
  Overwrite recipes that already exist (by default they are skipped).
.PARAMETER Validate
  Run `sloth check` and `sloth build` on every written recipe (needs target/release/sloth).
.NOTES
  Runs on Windows PowerShell 5.1 and PowerShell 7. Files are written as UTF-8 without BOM, LF.
  The .expect files are NOT generated: create them with the project's usual procedure, otherwise
  scripts/check_readme_assets.ps1 reports them as missing.
#>
param([switch]$Force, [switch]$Validate)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$utf8 = New-Object Text.UTF8Encoding $false
$cookbook = Join-Path $root 'docs/cookbook'
if (-not (Test-Path $cookbook)) { throw "folder not found: $cookbook" }

$Recipes = [ordered]@{}

# ---------------------------------------------------------------------------------------------
# 1. Raspberry Pi 4 case
# ---------------------------------------------------------------------------------------------
$Recipes['gallery_mechanical_enclosure.sloth'] = @'
sloth 1.2;

// Raspberry Pi 4 Model B case: base with standoffs and port cutouts, snap-in lid with vents
// and a GPIO ribbon slot. Both pieces are laid out side by side, in print pose.
// Board reference: 85 x 56 mm, M2.5 holes on a 58 x 49 mm pattern, 3.5 mm from the edges.

meta {
    title: "Raspberry Pi 4 case",
    intent: "Gallery: mechanical enclosure with standoffs, port cutouts and a vented lid",
    author: "Sloth gallery",
    version: "1.0",
};

process { printer: "bambu-a1", material: "petg", nozzle: 0.4mm, layer: 0.2mm };

param wall: Length = 2.4mm in 1.6mm..=4mm;
param gap: Length = 3.5mm in 2mm..=6mm;          // air between board edge and inner wall
param standoff_h: Length = 5mm in 3mm..=10mm;

const board_x: Length = 85mm;
const board_y: Length = 56mm;
const board_t: Length = 1.6mm;

const ix: Length = board_x + 2 * gap;            // inner size
const iy: Length = board_y + 2 * gap;
const ih: Length = 26mm;
const ox: Length = ix + 2 * wall;                // outer size
const oy: Length = iy + 2 * wall;
const oh: Length = ih + wall;

const bx0: Length = -board_x / 2;                // board corner, board centred in the case
const by0: Length = -board_y / 2;
const pcb_top: Length = wall + standoff_h + board_t;

// Cutout through the -Y wall, centred on board coordinate x.
fn side_port(x: Length, w: Length, h: Length, zc: Length) -> Solid {
    move(box([w, 4 * wall, h], "center"), by: [bx0 + x, -oy / 2, zc])
}

// Cutout through the +X wall, centred on board coordinate y.
fn end_port(y: Length, w: Length, h: Length, zc: Length) -> Solid {
    move(box([4 * wall, w, h], "center"), by: [ox / 2, by0 + y, zc])
}

part PiCase() {
    // ---- base -------------------------------------------------------------------------------
    let shell = rounded_box([ox, oy, oh], 3mm)
        - move(rounded_box([ix, iy, ih + 1mm], 1.5mm), by: [0mm, 0mm, wall]);

    let holes = [[3.5mm, 3.5mm], [61.5mm, 3.5mm], [3.5mm, 52.5mm], [61.5mm, 52.5mm]];
    let posts = union(for p in holes {
        move(standoff(standoff_h + 0.2mm, 6mm, 2.2mm), by: [bx0 + p.x, by0 + p.y, wall - 0.2mm])
    });

    // -Y long edge: USB-C power, two micro-HDMI, audio jack
    let usb_c = side_port(11.2mm, 10mm, 4.5mm, pcb_top + 1.6mm);
    let hdmi0 = side_port(26mm, 8.5mm, 4.5mm, pcb_top + 1.6mm);
    let hdmi1 = side_port(39.5mm, 8.5mm, 4.5mm, pcb_top + 1.6mm);
    let audio = move(rotate(cylinder(h: 4 * wall, d: 7mm, align: "center"), by: [90deg, 0deg, 0deg]),
                     by: [bx0 + 53.5mm, -oy / 2, pcb_top + 3mm]);

    // +X short edge: two USB stacks and Ethernet
    let usb_a = end_port(9mm, 15mm, 17mm, pcb_top + 8mm);
    let usb_b = end_port(27mm, 15mm, 17mm, pcb_top + 8mm);
    let eth = end_port(45.75mm, 17mm, 14.5mm, pcb_top + 7mm);

    // -X short edge: microSD slot under the board
    let sd = move(box([4 * wall, 13mm, 3.5mm], "center"), by: [-ox / 2, 0mm, wall + standoff_h - 1mm]);

    let base = shell + posts - usb_c - hdmi0 - hdmi1 - audio - usb_a - usb_b - eth - sd;

    // ---- lid (print pose: plate down, lip up) ------------------------------------------------
    let plate_t = 2mm;
    let lip = move(rounded_box([ix - 0.4mm, iy - 0.4mm, 4mm], 1.2mm), by: [0mm, 0mm, plate_t - 0.01mm])
        - move(rounded_box([ix - 3.6mm, iy - 3.6mm, 6mm], 0.6mm), by: [0mm, 0mm, plate_t - 1mm]);
    let vent = move(extrude(slot2d(34mm, 2.4mm), h: 6mm), by: [12mm, -21mm, -1mm]);
    let vents = linear_pattern(vent, 8, [0mm, 6mm, 0mm]);
    // the lid is flipped about X when closed, so the GPIO header (board y = 52.5 mm) maps to -y
    let gpio = move(rounded_box([53mm, 6.5mm, 10mm], 1mm), by: [bx0 + 32.5mm, -(by0 + 52.5mm), -2mm]);
    // rounded_box needs 2r <= every side, so the thin plate is a rounded rectangle extruded
    let lid = extrude(rect([ox, oy], r: 3mm), h: plate_t) + lip - vents - gpio;

    base + move(lid, by: [0mm, oy + 10mm, 0mm])
}
'@

# ---------------------------------------------------------------------------------------------
# 2. Desk organizer
# ---------------------------------------------------------------------------------------------
$Recipes['gallery_organic_blend.sloth'] = @'
sloth 1.2;

// Desk organizer: a twisted hexagonal pen cup rising from a rounded tray with a clip
// pocket and a tilted phone slot. Copper gradient on the cup, slate tray, engraved name.

meta {
    title: "Twisted desk organizer",
    intent: "Gallery: designed desk object, twisted extrusion, gradients and multi-color",
    author: "Sloth gallery",
    version: "1.0",
};

process { printer: "bambu-a1", material: "pla", nozzle: 0.4mm, layer: 0.2mm, max_colors: 4 };

param cup_d: Length = 66mm in 50mm..=72mm;
param cup_h: Length = 100mm in 70mm..=130mm;
param twist_angle: Angle = 60deg in 0deg..=120deg;
param cup_wall: Length = 2.4mm in 1.6mm..=4mm;

const tray_x: Length = 150mm;
const tray_y: Length = 90mm;
const tray_h: Length = 12mm;
const cup_x: Length = -40mm;
const taper_top: Num = 0.85;

part DeskOrganizer() {
    let slate = hex("#2E3440");
    let accent = hex("#F2AA5E");

    // ---- tray ---------------------------------------------------------------------------------
    let pocket = move(extrude(rect([58mm, 40mm], r: 8mm), h: 12mm), by: [30mm, -12mm, 3mm]);
    let phone = move(rotate(box([62mm, 11mm, 20mm], "center"), by: [-20deg, 0deg, 0deg]),
                     by: [30mm, 30mm, 14mm]);
    let tray = paint(rounded_box([tray_x, tray_y, tray_h], 5mm), color: slate);

    // ---- twisted pen cup ----------------------------------------------------------------------
    let outer = round2(ngon(6, d: cup_d), 6mm);
    let inner = round2(ngon(6, d: cup_d - 2 * cup_wall / cos(30deg)), 4.5mm);
    let cup = paint(extrude(outer, h: cup_h, twist: twist_angle, scale: taper_top), color: accent);
    // The cavity runs 4 mm past the rim (no coplanar sliver at the top). Twist and taper are
    // scaled with the extra height, so twist per mm and taper per mm match the outside exactly.
    let extra: Num = (cup_h + 4mm) / cup_h;
    let cavity = intersection([
        extrude(inner, h: cup_h + 4mm, twist: twist_angle * extra, scale: 1 + (taper_top - 1) * extra),
        move(box([cup_d * 2, cup_d * 2, cup_h + 8mm]), by: [0mm, 0mm, 4mm]),
    ]);

    tray + move(cup, by: [cup_x, 0mm, 0mm])
        - move(cavity, by: [cup_x, 0mm, 0mm])
        - pocket
        - phone
}
'@

# ---------------------------------------------------------------------------------------------
# 3. Posed mannequin
# ---------------------------------------------------------------------------------------------
$Recipes['gallery_low_poly_penguin.sloth'] = @'
sloth 1.2;

// Wooden artist's mannequin: smooth-blended field body, dark joint decals (paint_where),
// posed with an armature (waving left arm, reaching right arm, stepping left leg), standing
// on a chamfered, engraved pedestal. Front is -y, up is +z; soles at z = 0 before placing.

meta {
    title: "Posed mannequin",
    intent: "Gallery: fields, smooth unions, symmetry, decals, armature posing, mesh pedestal",
    author: "Sloth gallery",
    version: "1.0",
};

process { printer: "bambu-a1", material: "pla", nozzle: 0.4mm, layer: 0.2mm, max_colors: 4 };

param cell_size: Length = 0.8mm in 0.4mm..=1.5mm;

part Mannequin() {
    let wood = hex("#D9B38C");
    let joint = hex("#3B2F2A");
    let k = 2mm;

    // ---- torso, neck, head (centre line) ------------------------------------------------------
    let core = [
        move(field_ellipsoid(radii: [10mm, 6.5mm, 7mm]), by: [0mm, 0mm, 50mm]),       // pelvis
        field_cone(a: [0mm, 0mm, 52mm], b: [0mm, 0mm, 62mm], r1: 7mm, r2: 8mm),        // waist
        move(field_ellipsoid(radii: [13mm, 8mm, 12mm]), by: [0mm, 0mm, 67mm]),        // chest
        field_capsule(a: [-15mm, 0mm, 76mm], b: [15mm, 0mm, 76mm], r: 4mm),            // shoulders
        field_capsule(a: [0mm, 0mm, 78mm], b: [0mm, 0mm, 85mm], r: 3mm),               // neck
        move(field_ellipsoid(radii: [7mm, 8mm, 9.5mm]), by: [0mm, -0.5mm, 92mm]),      // head
    ];
    let trunk = fold(slice(core, 1, len(core)), core[0], |acc, f| smooth_union(acc, f, k: k));

    // ---- left limbs (+x); the right side is their mirror image ---------------------------------
    let arm = fold([
        field_cone(a: [18mm, 0mm, 76mm], b: [20mm, 0mm, 58mm], r1: 3.6mm, r2: 3mm),    // upper arm
        field_sphere(r: 3.4mm).move([20mm, 0mm, 58mm]),                                // elbow
        field_cone(a: [20mm, 0mm, 58mm], b: [21mm, 0mm, 42mm], r1: 3mm, r2: 2.3mm),    // forearm
        move(field_ellipsoid(radii: [2.4mm, 3.2mm, 4mm]), by: [21mm, 0mm, 38.5mm]),   // hand
    ], field_sphere(r: 4.4mm).move([17mm, 0mm, 76mm]), |acc, f| smooth_union(acc, f, k: k));

    let leg = fold([
        field_cone(a: [7mm, 0mm, 48mm], b: [7mm, 0mm, 27mm], r1: 5mm, r2: 3.8mm),      // thigh
        field_sphere(r: 4.3mm).move([7mm, 0mm, 27mm]),                                 // knee
        field_cone(a: [7mm, 0mm, 27mm], b: [7mm, 0mm, 5mm], r1: 3.8mm, r2: 2.6mm),     // shin
        move(field_ellipsoid(radii: [3.8mm, 7.5mm, 2.8mm]), by: [7mm, -3mm, 2.8mm]),  // foot
    ], field_sphere(r: 5mm).move([7mm, 0mm, 48mm]), |acc, f| smooth_union(acc, f, k: k));

    // plain union: arms must not web onto the chest, or the pose would stretch the web
    let body = union([trunk, symmetric(union([arm, leg]), axis: "x")]);

    // ---- joint decals (rest pose, before posing) ----------------------------------------------
    let joints = union([
        field_sphere(r: 3.6mm).move([0mm, 0mm, 81mm]),
        symmetric(union([
            field_sphere(r: 5.0mm).move([17mm, 0mm, 76mm]),
            field_sphere(r: 3.9mm).move([20mm, 0mm, 58mm]),
            field_sphere(r: 3.0mm).move([21mm, 0mm, 42mm]),
            field_sphere(r: 5.6mm).move([7mm, 0mm, 48mm]),
            field_sphere(r: 4.8mm).move([7mm, 0mm, 27mm]),
            field_sphere(r: 3.3mm).move([7mm, 0mm, 5mm]),
        ]), axis: "x"),
    ]);
    let painted = paint_where(paint(body, color: wood), region: joints, color: joint);

    // ---- armature and pose --------------------------------------------------------------------
    // Weights depend only on distance, so a child bone does not follow its parent: each
    // forearm/shin gets the total rotation about its own joint plus the move of that joint.
    // Left elbow after a -50deg swing about y: (31.07, 0, 65.96) -> move (13.07, 0, 7.96).
    // Right elbow after a -60deg swing about x: (-20, -15.59, 67) -> move (0, -15.59, 9).
    // Left knee after a -25deg swing about x: (7, -8.875, 28.97) -> move (0, -8.875, 1.97).
    let arm_rig = armature([
        {a: [0mm, 0mm, 50mm], b: [0mm, 0mm, 78mm], name: "spine"},
        {a: [-9mm, 0mm, 50mm], b: [9mm, 0mm, 50mm], name: "pelvis"},
        {a: [9mm, 0mm, 60mm], b: [9mm, 0mm, 74mm], name: "chest_l"},
        {a: [-9mm, 0mm, 60mm], b: [-9mm, 0mm, 74mm], name: "chest_r"},
        {a: [0mm, 0mm, 80mm], b: [0mm, 0mm, 101mm], name: "head"},
        {a: [18mm, 0mm, 76mm], b: [20mm, 0mm, 58mm], name: "l_upper"},
        {a: [20mm, 0mm, 58mm], b: [21mm, 0mm, 35mm], name: "l_fore"},
        {a: [-18mm, 0mm, 76mm], b: [-20mm, 0mm, 58mm], name: "r_upper"},
        {a: [-20mm, 0mm, 58mm], b: [-21mm, 0mm, 35mm], name: "r_fore"},
        {a: [7mm, 0mm, 48mm], b: [7mm, 0mm, 27mm], name: "l_thigh"},
        {a: [7mm, 0mm, 27mm], b: [7mm, 0mm, 4mm], name: "l_shin"},
        {a: [7mm, 0mm, 4mm], b: [7mm, -10mm, 2mm], name: "l_foot"},
        {a: [-7mm, 0mm, 48mm], b: [-7mm, 0mm, 27mm], name: "r_thigh"},
        {a: [-7mm, 0mm, 27mm], b: [-7mm, 0mm, 4mm], name: "r_shin"},
        {a: [-7mm, 0mm, 4mm], b: [-7mm, -10mm, 2mm], name: "r_foot"},
    ]);
    let posed = pose(painted, arm_rig, {
        head: {rotate: [0deg, 0deg, 20deg]},
        l_upper: {rotate: [0deg, -50deg, 0deg]},
        l_fore: {rotate: [0deg, -100deg, 0deg], pivot: [20mm, 0mm, 58mm], move: [13.07mm, 0mm, 7.96mm]},
        r_upper: {rotate: [-60deg, 0deg, 0deg]},
        r_fore: {rotate: [-90deg, 0deg, 0deg], pivot: [-20mm, 0mm, 58mm], move: [0mm, -15.59mm, 9mm]},
        l_thigh: {rotate: [-25deg, 0deg, 0deg]},
        l_shin: {rotate: [5deg, 0deg, 0deg], pivot: [7mm, 0mm, 27mm], move: [0mm, -8.875mm, 1.97mm]},
        l_foot: {rotate: [5deg, 0deg, 0deg], pivot: [7mm, 0mm, 27mm], move: [0mm, -8.875mm, 1.97mm]},
    }, falloff: 12mm);   // every surface point must be within falloff of some bone, or it tears

    // rest the lowest point (right sole) 0.6 mm inside the pedestal top, whatever the pose
    let figure = ground(field_to_solid(posed, cell: cell_size), z: 7.4mm);

    // ---- pedestal -----------------------------------------------------------------------------
    let ped_h = 8mm;
    let label = move(extrude(text2d("SLOTH", size: 6mm, align: "center"), h: 2mm), by: [0mm, -17mm, ped_h - 1mm]);
    let pedestal = paint(chamfer_box([64mm, 50mm, ped_h], c: 1.5mm), color: hex("#2E3440"))
        - paint(label, color: hex("#F2AA5E"));

    pedestal + move(figure, by: [0mm, 2mm, ped_h - 0.4mm])
}
'@

# ---------------------------------------------------------------------------------------------
$written = @()
foreach ($name in $Recipes.Keys) {
    $dest = Join-Path $cookbook $name
    if ((Test-Path $dest) -and -not $Force) {
        Write-Host "skipped (exists, use -Force): $name" -ForegroundColor Yellow
        continue
    }
    $body = ($Recipes[$name] -replace "`r`n", "`n").TrimEnd() + "`n"
    [IO.File]::WriteAllText($dest, $body, $utf8)
    Write-Host "written: docs/cookbook/$name" -ForegroundColor Green
    $written += $dest
}

if ($Validate -and $written.Count -gt 0) {
    $exe = if ($env:OS -eq 'Windows_NT') { 'sloth.exe' } else { 'sloth' }
    $sloth = Join-Path $root (Join-Path 'target/release' $exe)
    if (-not (Test-Path $sloth)) { throw "binary not found: $sloth (run cargo build --release -p sloth-cli)" }
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('sloth-gallery-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory $tmp | Out-Null
    $failed = 0
    try {
        foreach ($src in $written) {
            $leaf = Split-Path $src -Leaf
            foreach ($cmd in @(@('check', $src, '--lang', 'en'),
                               @('build', $src, '--lang', 'en', '--out', (Join-Path $tmp $leaf)))) {
                $ErrorActionPreference = 'Continue'
                $out = & $sloth @cmd 2>&1 | Out-String
                $code = $LASTEXITCODE
                $ErrorActionPreference = 'Stop'
                if ($code -ne 0) {
                    $failed++
                    Write-Host "FAILED: sloth $($cmd[0]) $leaf (exit $code)" -ForegroundColor Red
                    Write-Host $out
                } else {
                    Write-Host "ok: sloth $($cmd[0]) $leaf"
                    if ($out -match 'FRM-[WP]\d+') { Write-Host $out -ForegroundColor DarkYellow }
                }
            }
        }
    } finally {
        Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
    }
    if ($failed -gt 0) { throw "$failed command(s) failed" }
}

foreach ($src in $written) {
    if (-not (Test-Path ([IO.Path]::ChangeExtension($src, '.expect')))) {
        Write-Host "note: missing $([IO.Path]::GetFileNameWithoutExtension($src)).expect (check_readme_assets.ps1 will flag it)" -ForegroundColor Yellow
    }
}
Write-Host 'Next: scripts/render_readme_assets.ps1, then scripts/check_readme_assets.ps1'