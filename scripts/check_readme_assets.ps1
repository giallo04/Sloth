<#
.SYNOPSIS
  Checks README.md: every local link and image resolves, every #anchor matches a heading, the
  generated blocks are present and filled, generated PNGs stay under 400 KB, SVGs are well-formed,
  every diagram source has both renders and every gallery recipe has its .expect file.
.NOTES
  Runs on Windows PowerShell 5.1 and PowerShell 7 (used in CI).
#>
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$text = [IO.File]::ReadAllText((Join-Path $root 'README.md'), (New-Object Text.UTF8Encoding $false))
$problems = New-Object Collections.Generic.List[string]

$noCode = [regex]::Replace($text, '(?ms)^```.*?^```', '')
$anchors = @{}
foreach ($m in [regex]::Matches($noCode, '(?m)^#{1,6}\s+(.+?)\s*$')) {
    $slug = ($m.Groups[1].Value.ToLowerInvariant() -replace '[^\p{L}\p{N} _-]', '') -replace ' ', '-'
    $anchors[$slug] = $true
}

$targets = @()
$targets += [regex]::Matches($noCode, '\]\(([^)\s]+)\)') | ForEach-Object { $_.Groups[1].Value }
$targets += [regex]::Matches($noCode, '(?:src|href)="([^"]+)"') | ForEach-Object { $_.Groups[1].Value }
$targets = @($targets | Sort-Object -Unique)
foreach ($t in $targets) {
    if ($t -match '^(https?:|mailto:)') { continue }
    if ($t.StartsWith('#')) {
        if (-not $anchors.ContainsKey($t.Substring(1))) { $problems.Add("anchor without heading: $t") }
        continue
    }
    $path = ($t -split '[#?]')[0]
    if (-not (Test-Path (Join-Path $root $path))) { $problems.Add("missing file: $path") }
}

foreach ($name in 'gallery', 'diag') {
    $s = "<!-- ${name}:start -->"
    $e = "<!-- ${name}:end -->"
    $i = $text.IndexOf($s)
    $j = $text.IndexOf($e)
    if ($i -lt 0 -or $j -lt $i) { $problems.Add("markers $s / $e missing"); continue }
    $inner = $text.Substring($i + $s.Length, $j - $i - $s.Length)
    if ($name -eq 'diag' -and $inner -notmatch 'FRM-') { $problems.Add('diag block is empty: run scripts/render_readme_assets.ps1') }
}

foreach ($png in Get-ChildItem (Join-Path $root 'docs/img') -Filter *.png) {
    $generated = $png.Name -eq 'tail_preview.png' -or $png.Name -like 'gallery_*.png'
    if ($png.Length -gt 400KB) {
        if ($generated) { $problems.Add("$($png.Name) is $([Math]::Round($png.Length / 1KB)) KB (limit 400 KB)") }
        else { Write-Host "note: $($png.Name) is $([Math]::Round($png.Length / 1KB)) KB" -ForegroundColor Yellow }
    }
}
foreach ($svg in Get-ChildItem (Join-Path $root 'docs/img') -Filter *.svg) {
    try { [void][xml][IO.File]::ReadAllText($svg.FullName) } catch { $problems.Add("invalid SVG: $($svg.Name)") }
}
foreach ($puml in Get-ChildItem (Join-Path $root 'docs/diagrams') -Filter *.puml) {
    foreach ($suffix in '', '-dark') {
        $svg = Join-Path $root "docs/img/$($puml.BaseName)$suffix.svg"
        if (-not (Test-Path $svg)) { $problems.Add("diagram not rendered: docs/img/$($puml.BaseName)$suffix.svg") }
    }
}
foreach ($recipe in Get-ChildItem (Join-Path $root 'docs/cookbook') -Filter 'gallery_*.sloth') {
    if (-not (Test-Path ([IO.Path]::ChangeExtension($recipe.FullName, '.expect')))) { $problems.Add("missing .expect for $($recipe.Name)") }
}

if ($problems.Count -gt 0) {
    $problems | ForEach-Object { Write-Host "  $_" -ForegroundColor Red }
    Write-Host "README check failed: $($problems.Count) problem(s)." -ForegroundColor Red
    exit 1
}
Write-Host "README check passed ($($targets.Count) links and images)." -ForegroundColor Green