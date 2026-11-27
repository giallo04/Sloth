$ErrorActionPreference = 'Continue'
$utf8 = New-Object System.Text.UTF8Encoding($false)

$ok   = Join-Path $env:TEMP 'm29_ok.forma'
$bad  = Join-Path $env:TEMP 'm29_bad.forma'
$bad2 = Join-Path $env:TEMP 'm29_bad2.forma'
$outd = Join-Path $env:TEMP 'm29_out'

[IO.File]::WriteAllText($ok, @'
forma 1.2;

part Handle {
    sweep(circle(d: 3mm), spline([[0mm, 0mm, 0mm], [10mm, 0mm, 10mm], [20mm, 0mm, 10mm], [30mm, 0mm, 0mm]], segments: 16))
}

part Coil {
    pipe(helix(8mm, 6mm, 3), d: 2mm)
}

part Twisted {
    sweep(rect([6mm, 2mm]), path([[0mm, 0mm, 0mm], [0mm, 0mm, 20mm]]), twist: 90deg, scale: 0.5)
}
'@, $utf8)

"--- e2e: check valido ---"
$o = cargo run -q -p forma-cli -- check $ok 2>&1 | ForEach-Object { "$_" }
$o | Select-Object -Last 10
if ($LASTEXITCODE -ne 0) { throw "e2e: check valido exit $LASTEXITCODE" }

"--- e2e: check con path non valido (atteso E4010) ---"
$o = cargo run -q -p forma-cli -- check $bad 2>&1 | ForEach-Object { "$_" }
$o | Select-Object -Last 8
if ($LASTEXITCODE -eq 0 -or -not ($o -match 'E4010')) { throw "e2e: atteso E4010 da check" }

"--- e2e: build valido (nessun errore FRM-E*, ammessi solo rilievi DFAM FRM-P*) ---"
$o = cargo run -q -p forma-cli -- build $ok --out $outd 2>&1 | ForEach-Object { "$_" }
$o | Select-Object -Last 10
if ($o -match 'FRM-E') { throw "e2e: errore non atteso in build" }

"--- e2e: build con percorso chiuso (atteso E5310) ---"
$o = cargo run -q -p forma-cli -- build $bad2 --out $outd 2>&1 | ForEach-Object { "$_" }
$o | Select-Object -Last 8
if ($LASTEXITCODE -eq 0 -or -not ($o -match 'E5310')) { throw "e2e: atteso E5310 da build" }

"--- e2e: stesso sorgente con --kernel fallback ---"
$o = cargo run -q -p forma-cli -- build $ok --out $outd --kernel fallback 2>&1 | ForEach-Object { "$_" }
$o | Select-Object -Last 6
if ($o -match 'FRM-E') { throw "e2e: errore non atteso in build fallback" }

"GATE VERDE. Nessun commit fatto (resta loft)."