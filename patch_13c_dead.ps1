# M-36 13c: rimuove edit_distance e closest (codice morto dopo la rimozione di check_named_args).
# Eseguire dalla radice del repo:  powershell -File .\patch_13c_dead.ps1
# File solo ASCII.
$ErrorActionPreference = 'Stop'
$enc = New-Object System.Text.UTF8Encoding($false)
$path = Join-Path (Get-Location) 'crates\forma-eval\src\stdlib.rs'
if (-not (Test-Path $path)) { throw "File non trovato: $path (eseguire dalla radice del repo)" }
$raw = [IO.File]::ReadAllText($path, [Text.Encoding]::UTF8)
$crlf = $raw.Contains("`r`n")
$script:cur = $raw -replace "`r`n", "`n"

function Remove-BraceBlock {
    param([string]$Anchor)
    $t = $script:cur
    $i = $t.IndexOf($Anchor)
    if ($i -lt 0) { throw "Ancora assente: $Anchor" }
    if ($t.IndexOf($Anchor, $i + 1) -ge 0) { throw "Ancora non unica: $Anchor" }
    $start = $t.LastIndexOf("`n", $i) + 1
    while ($start -gt 1) {
        $prevEnd = $start - 1
        if ($prevEnd -lt 1) { break }
        $prevStart = $t.LastIndexOf("`n", $prevEnd - 1) + 1
        $line = $t.Substring($prevStart, $prevEnd - $prevStart).TrimStart()
        if ($line.StartsWith('///') -or $line.StartsWith('#[')) { $start = $prevStart } else { break }
    }
    $open = $t.IndexOf('{', $i)
    if ($open -lt 0) { throw "Graffa non trovata dopo: $Anchor" }
    $depth = 0
    $end = -1
    for ($k = $open; $k -lt $t.Length; $k++) {
        $c = $t[$k]
        if ($c -eq '{') { $depth++ }
        elseif ($c -eq '}') { $depth--; if ($depth -eq 0) { $end = $k; break } }
    }
    if ($end -lt 0) { throw "Graffa di chiusura non trovata per: $Anchor" }
    $nl = $t.IndexOf("`n", $end)
    if ($nl -lt 0) { $nl = $t.Length - 1 }
    $endExcl = $nl + 1
    if ($endExcl -lt $t.Length -and $t[$endExcl] -eq "`n") { $endExcl++ }
    $script:cur = $t.Remove($start, $endExcl - $start)
}

Remove-BraceBlock 'fn edit_distance('
Remove-BraceBlock 'fn closest<'

$out = if ($crlf) { $script:cur -replace "`n", "`r`n" } else { $script:cur }
[IO.File]::WriteAllText($path, $out, $enc)
Write-Host 'Rimosse edit_distance e closest da stdlib.rs.'
$left = Select-String -Path crates\*\src\*.rs, crates\*\tests\*.rs -Pattern '\bedit_distance\b|\bclosest\b' | Where-Object { $_.Path -like '*forma-eval*' }
if ($left) { Write-Warning 'Riferimenti residui in forma-eval (probabili test da togliere o spostare):'; $left | ForEach-Object { "{0}:{1}: {2}" -f $_.Path, $_.LineNumber, $_.Line.Trim() } } else { Write-Host 'Nessun riferimento residuo in forma-eval.' }
Write-Host 'Ora: cargo fmt --all; cargo clippy --workspace --all-targets -- -D warnings; cargo test --workspace --no-fail-fast'