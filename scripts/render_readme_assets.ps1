<#
.SYNOPSIS
  Regenerates the generated parts of README.md from the real sloth binary:
  docs/img/tail_preview.png, the gallery (docs/img/gallery_<slot>.png and the table between
  the gallery markers) and the diagnostic examples between the diag markers.
.PARAMETER Size
  Preview size in px (default 320). README shows the images at 260-300 px.
.PARAMETER SkipBuild
  Use the existing target/release binary instead of running cargo build.
.NOTES
  Runs on Windows PowerShell 5.1 and PowerShell 7. Gallery recipes that do not exist yet are skipped.
#>
param([int]$Size = 320, [switch]$SkipBuild)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$utf8 = New-Object Text.UTF8Encoding $false
$maxBytes = 400KB

# Gallery order: first row left to right, then the second row.
$Gallery = @(
    @{ Slot = 'mechanical_enclosure'; Title = 'Enclosure and fasteners' },
    @{ Slot = 'organic_lattice';      Title = 'Lattice and fields' },
    @{ Slot = 'armature_pose';        Title = 'Posable armature' },
    @{ Slot = 'mechanical_assembly';  Title = 'Mated assembly' },
    @{ Slot = 'organic_blend';        Title = 'Blended multi-color form' },
    @{ Slot = 'armature_figure';      Title = 'Posed figure' }
)
# Extra preview arguments for a recipe that produces more than one image, for example:
# $PreviewArgs['mechanical_enclosure'] = @('--part', 'Plate')
$PreviewArgs = @{}

if (-not $SkipBuild) {
    $ErrorActionPreference = 'Continue'
    & cargo build --release -p sloth-cli
    $code = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    if ($code -ne 0) { throw 'cargo build failed' }
}
$exe = if ($env:OS -eq 'Windows_NT') { 'sloth.exe' } else { 'sloth' }
$sloth = Join-Path $root (Join-Path 'target/release' $exe)
if (-not (Test-Path $sloth)) { throw "binary not found: $sloth" }

$tmp = Join-Path ([IO.Path]::GetTempPath()) ('sloth-readme-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory $tmp | Out-Null

function Invoke-Sloth([string[]]$SlothArgs, [string]$WorkDir) {
    $o = Join-Path $tmp ([guid]::NewGuid().ToString('N') + '.out')
    $e = Join-Path $tmp ([guid]::NewGuid().ToString('N') + '.err')
    $line = ($SlothArgs | Where-Object { $_ } | ForEach-Object {
        if ($_ -match '[\s"]') { '"' + ($_ -replace '"', '\"') + '"' } else { $_ } }) -join ' '
    $p = Start-Process -FilePath $sloth -ArgumentList $line -WorkingDirectory $WorkDir -NoNewWindow -Wait -PassThru `
        -RedirectStandardOutput $o -RedirectStandardError $e
    [pscustomobject]@{ Code = $p.ExitCode; Out = [IO.File]::ReadAllText($o, $utf8); Err = [IO.File]::ReadAllText($e, $utf8) }
}

function Save-Preview([string]$Src, [string]$Dest, [string[]]$Extra) {
    $outDir = Join-Path $tmp ([IO.Path]::GetFileNameWithoutExtension($Src))
    $a = @('preview', $Src, '--view', 'iso', '--size', "$Size", '--no-legend', '--out', $outDir)
    if ($Extra) { $a += $Extra }
    $r = Invoke-Sloth $a $root
    if ($r.Code -ne 0) { throw "sloth preview failed on $Src (exit $($r.Code)):`n$($r.Err)$($r.Out)" }
    $pngs = @(Get-ChildItem $outDir -Filter *.png -Recurse)
    if ($pngs.Count -ne 1) {
        throw "$Src produced $($pngs.Count) images ($(($pngs | ForEach-Object Name) -join ', ')): set its arguments in `$PreviewArgs"
    }
    Copy-Item $pngs[0].FullName $Dest -Force
    $len = (Get-Item $Dest).Length
    $kb = [Math]::Round($len / 1KB)
    if ($len -gt $maxBytes) { throw "$Dest is $kb KB, over 400 KB: run with a smaller -Size" }
    Write-Host ('{0}  ({1} KB)' -f $Dest.Substring($root.Length + 1), $kb)
}

# First diagnostic whose header matches $CodeRx, with its source, caret, help and fix lines.
function Get-FirstDiagnostic([string]$Text, [string]$CodeRx) {
    $lines = $Text -split "\r?\n"
    for ($k = 0; $k -lt $lines.Count; $k++) {
        if ($lines[$k] -match $CodeRx) {
            $block = @($lines[$k])
            for ($i = $k + 1; $i -lt $lines.Count; $i++) {
                if ($lines[$i] -match '^(\s+\S|\d|help:|fix:|note:)') { $block += $lines[$i] } else { break }
            }
            return ($block -join "`n")
        }
    }
    return $null
}

function Set-Block([string]$Text, [string]$Name, [string]$Body) {
    $start = "<!-- ${Name}:start -->"
    $end = "<!-- ${Name}:end -->"
    $i = $Text.IndexOf($start)
    $j = $Text.IndexOf($end)
    if ($i -lt 0 -or $j -lt $i) { throw "README.md: markers $start / $end not found" }
    $Text.Substring(0, $i + $start.Length) + "`n" + $Body.TrimEnd() + "`n" + $Text.Substring($j)
}

try {
    $readmePath = Join-Path $root 'README.md'
    $readme = [IO.File]::ReadAllText($readmePath, $utf8) -replace "`r`n", "`n"

    # 1. Quick-start preview
    Save-Preview (Join-Path $root 'docs/cookbook/field_06_tapered_tube.sloth') (Join-Path $root 'docs/img/tail_preview.png') @()

    # 2. Gallery
    $present = @()
    foreach ($g in $Gallery) {
        $src = Join-Path $root "docs/cookbook/gallery_$($g.Slot).sloth"
        if (-not (Test-Path $src)) { Write-Host "skipped (no recipe yet): gallery_$($g.Slot).sloth" -ForegroundColor Yellow; continue }
        $extra = if ($PreviewArgs.ContainsKey($g.Slot)) { $PreviewArgs[$g.Slot] } else { @() }
        Save-Preview $src (Join-Path $root "docs/img/gallery_$($g.Slot).png") $extra
        $present += $g
    }
    $lines = @('<!-- Generated by scripts/render_readme_assets.ps1: do not edit by hand. -->')
    if ($present.Count -gt 0) {
        $lines += '<table>'
        for ($i = 0; $i -lt $present.Count; $i += 3) {
            $lines += '<tr>'
            foreach ($g in @($present[$i..([Math]::Min($i + 2, $present.Count - 1))])) {
                $f = "gallery_$($g.Slot)"
                $lines += '<td align="center" valign="top" width="33%">'
                $lines += "<a href=""docs/cookbook/$f.sloth""><img src=""docs/img/$f.png"" alt=""$($g.Title): render of $f.sloth"" width=""260""></a><br>"
                $lines += "<sub><b>$($g.Title)</b></sub><br>"
                $lines += "<a href=""docs/cookbook/$f.sloth""><sub>$f.sloth</sub></a>"
                $lines += '</td>'
            }
            $lines += '</tr>'
        }
        $lines += '</table>'
    }
    $readme = Set-Block $readme 'gallery' ($lines -join "`n")

    # 3. Real diagnostics: a front-end error from `check`, a DFAM finding from `build`
    $r = Invoke-Sloth @('check', 'bad.sloth', '--format', 'text', '--lang', 'en') (Join-Path $root 'tests/diag/E4012')
    $front = Get-FirstDiagnostic ($r.Err + "`n" + $r.Out) 'error\[FRM-E4012\]'
    if (-not $front) { throw "no FRM-E4012 in the output of sloth check:`n$($r.Err)$($r.Out)" }
    $r = Invoke-Sloth @('build', 'field_06_tapered_tube.sloth', '--format', 'text', '--lang', 'en', '--out', (Join-Path $tmp 'diag_build')) (Join-Path $root 'docs/cookbook')
    $dfam = Get-FirstDiagnostic ($r.Err + "`n" + $r.Out) 'warning\[FRM-P0002\]'
    if (-not $dfam) { throw "no FRM-P0002 in the output of sloth build:`n$($r.Err)$($r.Out)" }
    $fence = '```'
    $diag = @(
        '<!-- Generated by scripts/render_readme_assets.ps1: do not edit by hand. -->',
        '',
        '`sloth check` reports source errors with a span and, where it is safe, a fix that `sloth check --fix` applies:',
        '',
        ($fence + 'text'), $front, $fence,
        '',
        '`sloth build` adds DFAM findings measured on the mesh. They name the part and give the measured values (here, the quick-start tail):',
        '',
        ($fence + 'text'), $dfam, $fence
    ) -join "`n"
    $readme = Set-Block $readme 'diag' $diag

    [IO.File]::WriteAllText($readmePath, $readme, $utf8)
    Write-Host 'README.md updated.' -ForegroundColor Green
} finally {
    Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
}