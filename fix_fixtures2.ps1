$ErrorActionPreference = 'Stop'
$utf8 = New-Object System.Text.UTF8Encoding $false
$p = Join-Path (Get-Location).Path 'docs\STATUS.md'
$raw = [System.IO.File]::ReadAllText($p, $utf8)
$crlf = $raw.Contains("`r`n")
$t = $raw.Replace("`r`n", "`n")

function Rep([string]$old, [string]$new) {
    $i = $script:t.IndexOf($old, [System.StringComparison]::Ordinal)
    if ($i -lt 0) { throw "non trovato: $old" }
    if ($script:t.IndexOf($old, $i + 1, [System.StringComparison]::Ordinal) -ge 0) { throw "non univoco: $old" }
    $script:t = $script:t.Substring(0, $i) + $new + $script:t.Substring($i + $old.Length)
    Write-Host ("ok   " + $old.Substring(0, [Math]::Min(50, $old.Length)))
}

# 1. Elenco fixture: dal marcatore fino a "Senza fixture:" (esclusa)
$a = 'Restano fixture in `tests/diag`:'
$b = 'Senza fixture:'
$ia = $t.IndexOf($a, [System.StringComparison]::Ordinal)
$ib = $t.IndexOf($b, [System.StringComparison]::Ordinal)
if ($ia -lt 0 -or $ib -lt $ia) { throw "blocco fixture non trovato" }
if ($t.IndexOf($a, $ia + 1, [System.StringComparison]::Ordinal) -ge 0) { throw "blocco fixture non univoco" }
$newBlock = @'
Fixture in `tests/diag` (runner `crates/forma-core/tests/diag_fixtures.rs`, usa `build_source`, rigenera con `UPDATE_EXPECT=1`, `opts.txt` opzionale per i limiti): presenti E1001-E1008 (test del lexer), E2001, E3001, E3003, E4001, E4010, E4012, E4013, E4040, E4201, E4203, E5102, E5110, E5111, E5120, E5201, W5201, I5001, E5302, E5311, E5312, E5313, E5315, E5330, E5332, E5340-E5343, E9001, E9002, E9003, W5301, W5344 (l'elenco dei mancanti era datato: la maggior parte esisteva gia'). Mancano ancora fixture per `E2040`, `E2041`, `E9004`, `E5402`. Voci di catalogo con `help` aggiunte per `W5201` e `I5001` (la fixture `W5201` falliva con help vuoto). 
'@
$newBlock = $newBlock.TrimEnd("`n") + ' '
$t = $t.Substring(0, $ia) + $newBlock + $t.Substring($ib)
Write-Host "ok   elenco fixture"

# 2. Senza fixture: togliere i codici ora coperti
Rep '`E4030`, `E5110`, `E5111`, `E5120`, `W9903`' '`E4030`, `W9903`'

# 3. Ultimo aggiornamento
Rep 'M-44c, M-44d, scanner M-21; selezione' 'M-44c, M-44d, scanner M-21, fixture M-21; selezione'

# 4. Ricetta cookbook M-44d
Rep '`chamfer.faces`. Resta solo `draft`' '`chamfer.faces`, ricetta `edges_05_faces`. Resta solo `draft`'

# 5. Debito: due note nuove prima della voce "Pulizia"
$debt = @'
- Limiti: `E9002` (`max_loop_iterations`) conta solo l'espressione `a..b`; `range()` e `for` su liste non sono soggetti al limite.
- Type checker: `E4090` (lista vuota) ignora l'annotazione di tipo: `let e: List<Length> = [];` da' comunque errore, quindi `E5111` e' raggiungibile solo con una lista vuota prodotta a runtime (es. `for ... where` che filtra tutto).
- Pulizia: commenti con caratteri corrotti
'@
Rep '- Pulizia: commenti con caratteri corrotti' $debt.TrimEnd("`n")

if ($crlf) { $t = $t.Replace("`n", "`r`n") }
[System.IO.File]::WriteAllText($p, $t, $utf8)
Write-Host "Fatto."