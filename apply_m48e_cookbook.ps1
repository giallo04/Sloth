# apply_m48e_cookbook.ps1 - ricette cookbook per f_repeat, f_mirror, lattice graduato
$ErrorActionPreference = 'Stop'
$root = (Get-Location).Path
$utf8 = New-Object System.Text.UTF8Encoding($false)

$recipes = [ordered]@{
'field_01_repeat' = @'
forma 1.2;
part Bead_row() {
    field_to_solid(
        f_repeat(field_sphere(r: 2mm), period: 3mm, count: 4),
        quality: "draft",
    )
}
'@
'field_02_mirror' = @'
forma 1.2;
part Twin_blob() {
    field_to_solid(
        f_mirror(move(field_sphere(r: 2mm), by: [1mm, 0mm, 0mm]), axis: "x"),
        quality: "draft",
    )
}
'@
'field_03_graded_lattice' = @'
forma 1.2;
part Graded_ball() {
    lattice(
        sphere(d: 12mm),
        period: 6mm,
        thickness: 1mm,
        thickness_end: 3mm,
        grade_from: -6mm,
        grade_to: 6mm,
        quality: "draft",
    )
}
'@
}
$expect = "stl: 1`n3mf: 1`n"

foreach ($k in $recipes.Keys) {
    foreach ($ext in 'forma', 'expect') {
        $p = Join-Path $root "docs\cookbook\$k.$ext"
        if (Test-Path $p) { throw "Esiste gia': docs\cookbook\$k.$ext" }
    }
}

$statPath = Join-Path $root 'docs\status.md'
$stat = [System.IO.File]::ReadAllText($statPath, $utf8)
$old = ' Mancano ricette cookbook per `f_repeat`, `f_mirror` e `lattice` graduato.'
$new = ' Ricette cookbook `field_01_repeat`, `field_02_mirror`, `field_03_graded_lattice`.'
if (-not $stat.Contains($old)) { throw 'Ancora non trovata in docs\status.md (apply_m48e.ps1 non eseguito?)' }
$stat = $stat.Replace($old, $new)

foreach ($k in $recipes.Keys) {
    [System.IO.File]::WriteAllText((Join-Path $root "docs\cookbook\$k.forma"), ($recipes[$k] -replace "`r`n", "`n").TrimEnd() + "`n", $utf8)
    [System.IO.File]::WriteAllText((Join-Path $root "docs\cookbook\$k.expect"), $expect, $utf8)
}
[System.IO.File]::WriteAllText($statPath, $stat, $utf8)
Write-Host "OK: 3 ricette create, status.md aggiornato" -ForegroundColor Green