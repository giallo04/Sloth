# scripts\fix-docs-split.ps1
$ErrorActionPreference = 'Stop'
$root = (& git rev-parse --show-toplevel).Trim()
Set-Location $root
$enc = New-Object System.Text.UTF8Encoding($false)

# 1. test: leggere language.md + language-full.md
$tp = Join-Path $root 'crates\forma-core\tests\p0_pipeline.rs'
$t = [IO.File]::ReadAllText($tp, $enc)
$old = 'let md = include_str!("../../../docs/language.md");'
if (-not $t.Contains($old)) { throw 'riga include_str! non trovata nel test' }
$new = 'let md_all = [include_str!("../../../docs/language.md"), include_str!("../../../docs/language-full.md")].join("\n");' + "`n    " + 'let md = md_all.as_str();'
$t = $t.Replace($old, $new)
$t = $t.Replace('"nessun blocco completo in docs/language.md"', '"nessun blocco completo in docs/language.md e language-full.md"')
[IO.File]::WriteAllText($tp, $t, $enc)

# 2. status.md: esito verificato del punto 5 di M-51 e riga M-37
$sp = Join-Path $root 'docs\status.md'
$s = [IO.File]::ReadAllText($sp, $enc).Replace("`r`n", "`n")
$m = [regex]::Match($s, '(?m)^5\. `rotate`/`scale` su `Field`: da verificare.*$')
if (-not $m.Success) { throw 'punto 5 di M-51 non trovato' }
$fact = '5. `rotate`/`scale` su `Field`: verificati il 29/11 con `scripts\check-field-transforms.ps1`. `move` funziona (controllo positivo); `rotate` e `scale` danno `E4010` ("expects Solid, got Field"): errore chiaro, nessun risultato silenziosamente sbagliato. Da fare: nodi `FRotate`/`FScale` (punto trasformato con l''inverso; distanza esatta per rotazione e scala uniforme, solo segno per scala non uniforme; bound dagli otto angoli del box) e overload per tipo nel typeck.'
$s = $s.Remove($m.Index, $m.Length).Insert($m.Index, $fact)
$o2 = 'ridurre a 3-4k token con l''indice delle firme generato dal registro.'
if ($s.Contains($o2)) {
    $s = $s.Replace($o2, 'fatto il 29/11: `language.md` (~2k token), `language-full.md` e `reference.md` (generata); resta un indice delle firme per `language.md` se serve.')
} else { Write-Warning 'riga M-37 punto 1 non trovata' }
[IO.File]::WriteAllText($sp, $s, $enc)

# 3. generatore da adattare
"`n--- scripts\gen-language-ref.ps1 ---"
Get-Content (Join-Path $root 'scripts\gen-language-ref.ps1')

# 4. test
cargo test -p forma-core --test p0_pipeline m37 2>&1 | Select-Object -Last 8