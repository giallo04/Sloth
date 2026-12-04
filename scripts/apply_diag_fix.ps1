$ErrorActionPreference = "Continue"
chcp 65001 | Out-Null
$utf8 = New-Object System.Text.UTF8Encoding($false)

function Rollback($msg) {
  Write-Host "`nFALLITO: $msg" -ForegroundColor Red
  git checkout -- crates docs
  Write-Host "crates e docs ripristinati (git checkout). Nessun commit." -ForegroundColor Yellow
  exit 1
}

function RunCargo($label, [string[]]$cargoArgs, $filter) {
  Write-Host "`n== cargo $($cargoArgs -join ' ')" -ForegroundColor Cyan
  $out = & cmd /c "cargo $($cargoArgs -join ' ') 2>&1"
  $code = $LASTEXITCODE
  $out | Select-String $filter | ForEach-Object { $_.Line }
  if ($code -ne 0) { Rollback "$label fallito (exit $code)" }
}

# Pre-condizione: crates e docs puliti
if (git status --porcelain crates docs) {
  Write-Host "crates/docs hanno modifiche non committate: committale o salvale prima." -ForegroundColor Red
  exit 1
}

# ---------- 1) i18n.rs: tre voci di catalogo ----------
$i = (Resolve-Path ".\crates\forma-diag\src\i18n.rs").Path
$t = [System.IO.File]::ReadAllText($i, $utf8)
if ($t -match 'FRM-E4052') { Rollback "i18n.rs contiene gia' E4052" }

$nuove = @'
        e(
            "FRM-E4052",
            "tolerances must not be negative: give `pm`, or `plus` and `minus`, as values >= 0",
            "le tolleranze non possono essere negative: usa `pm`, oppure `plus` e `minus`, con valori >= 0",
        ),
        e(
            "FRM-E7002",
            "the source file could not be read: check that the path exists, is a file and is readable",
            "il file sorgente non pu\u{f2} essere letto: controlla che il percorso esista, sia un file e sia leggibile",
        ),
        e(
            "FRM-E8001",
            "invalid command-line option or environment value (for example `FORMA_KERNEL` must be `auto` or `manifold`): read the message for the accepted values",
            "opzione da riga di comando o valore d'ambiente non valido (per esempio `FORMA_KERNEL` deve essere `auto` o `manifold`): leggi il messaggio per i valori accettati",
        ),
'@
$rx = [regex]'(?s)(\r?\n)(    \];\r?\n\r?\n    /// Cerca la voce di un codice)'
if (-not $rx.IsMatch($t)) { Rollback "ancora di ENTRIES non trovata in i18n.rs" }
$t = $rx.Replace($t, { param($m) $m.Groups[1].Value + $nuove.TrimEnd() + $m.Groups[1].Value + $m.Groups[2].Value }, 1)
[System.IO.File]::WriteAllText($i, $t, $utf8)

# ---------- 2) main.rs: costanti + eprintln ----------
$m = (Resolve-Path ".\crates\forma-cli\src\main.rs").Path
$t = [System.IO.File]::ReadAllText($m, $utf8)
$n1 = ([regex]::Matches($t, 'error\[FRM-E8001\]')).Count
$n2 = ([regex]::Matches($t, 'error\[FRM-E7002\]')).Count
if ($n1 -eq 0 -or $n2 -eq 0) { Rollback "occorrenze E8001/E7002 non trovate in main.rs" }
$t = $t.Replace('error[FRM-E8001]', 'error[FRM-{CODE_CLI_CONFIG}]').Replace('error[FRM-E7002]', 'error[FRM-{CODE_READ_FAILED}]')
$rxMain = [regex]'(?m)^fn main\b'
if (-not $rxMain.IsMatch($t)) { Rollback "fn main non trovata in main.rs" }
$consts = "const CODE_READ_FAILED: &str = `"E7002`";`nconst CODE_CLI_CONFIG: &str = `"E8001`";`n`n"
$t = $rxMain.Replace($t, { param($x) $consts + $x.Value }, 1)
[System.IO.File]::WriteAllText($m, $t, $utf8)
"main.rs: $n1 x E8001, $n2 x E7002 sostituiti"

# ---------- 3) stdlib.rs: E4052 ----------
$s = (Resolve-Path ".\crates\forma-eval\src\stdlib.rs").Path
$t = [System.IO.File]::ReadAllText($s, $utf8)
$a = 'Err("`pm` cannot be negative (E4052)".into())'
$b = 'Err("`plus` and `minus` cannot be negative (E4052)".into())'
if (-not $t.Contains($a) -or -not $t.Contains($b)) { Rollback "righe E4052 in stdlib.rs diverse dall'atteso (incolla le righe 3870-3890)" }
$t = $t.Replace($a, 'Err(format!("`pm` cannot be negative ({CODE_TOL_NEGATIVE})").into())')
$t = $t.Replace($b, 'Err(format!("`plus` and `minus` cannot be negative ({CODE_TOL_NEGATIVE})").into())')
$t = $t.TrimEnd() + "`n`n/// Codice del catalogo per tolleranze negative.`nconst CODE_TOL_NEGATIVE: &str = `"E4052`";`n"
[System.IO.File]::WriteAllText($s, $t, $utf8)

# ---------- 4) test e build ----------
RunCargo "test forma-diag" @("test","-p","forma-diag") 'test result|FAILED|panicked|^error'

$m36 = Get-ChildItem .\crates -Recurse -Filter m36_diag_docs.rs | Select-Object -First 1
if ($m36) {
  $crate = Split-Path (Split-Path $m36.FullName -Parent) -Parent | Split-Path -Leaf
  RunCargo "m36_diag_docs" @("test","-p",$crate,"--test","m36_diag_docs") 'test result|FAILED|panicked|^error'
}

RunCargo "build forma-cli" @("build","--release","-p","forma-cli") 'Finished|^error'

# ---------- 5) STATUS + commit ----------
$p = ".\docs\STATUS.md"
$st = Get-Content $p -Raw -Encoding UTF8
$nota = @'

### 10h. Catalogo diagnostici (sessione 7)

- Aggiunte al catalogo `i18n.rs` le voci `E4052` (tolleranze negative), `E7002` (file non leggibile), `E8001` (opzione/ambiente CLI non valido).
- I tre codici sono ora emessi tramite costanti (`CODE_TOL_NEGATIVE`, `CODE_READ_FAILED`, `CODE_CLI_CONFIG`) per soddisfare `every_registered_code_is_emitted_somewhere`.
- `E7002`/`E8001` restano stampati con `eprintln!` dal CLI, non come `Diagnostic`: non compaiono in `--json` (da fare: helper `cli_error`).
- Verificato: `cargo test -p forma-diag`, `m36_diag_docs` (se presente) e build release di `forma-cli`. Suite completa non eseguita.
'@
Set-Content $p ($st.TrimEnd() + "`r`n" + $nota) -Encoding UTF8 -NoNewline

git add crates docs
git commit -m "diag: catalogo E4052/E7002/E8001 con codici emessi via costanti"
Write-Host "`nOK: commit creato." -ForegroundColor Green