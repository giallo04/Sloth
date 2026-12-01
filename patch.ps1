cd C:\Users\giabe\Desktop\Forma_project\forma
$ErrorActionPreference = "Stop"
$enc = New-Object System.Text.UTF8Encoding($false)
function Read-Src($p) { [IO.File]::ReadAllText((Resolve-Path $p), [Text.Encoding]::UTF8) }

# 1) Build: se fallisce, stop (nessun commit)
cmd /c "cargo build --release -p forma-cli > build.log 2>&1"
if ($LASTEXITCODE -ne 0) {
  Select-String -Path build.log -Pattern '^error' -Context 0,8 | Select-Object -First 30
  throw "Build fallita: nessun commit. Incollami le righe error qui sopra."
}

# 2) Test mirati (meshing, adattivo, colore)
cmd /c "cargo test --release -p forma-kernel field > test_kernel.log 2>&1"
if ($LASTEXITCODE -ne 0) { Get-Content test_kernel.log | Select-Object -Last 40; throw "Test forma-kernel falliti: nessun commit." }
cmd /c "cargo test --release -p forma-core --test m58_adaptive_cache --test m57_color_survival > test_core.log 2>&1"
if ($LASTEXITCODE -ne 0) { Get-Content test_core.log | Select-Object -Last 40; throw "Test forma-core falliti: nessun commit." }

# 3) Pulizia file temporanei (anche quelli gia' committati)
$tmp = @("candidates.txt","extract.txt","hooks.txt","build.log","run.log","est.log","test_kernel.log","test_core.log")
$tmp | ForEach-Object { if (Test-Path $_) { Remove-Item $_ -Force } }
Get-ChildItem examples -Filter "_*.forma" | Remove-Item -Force
Get-ChildItem . -Filter "*.log" -File | Remove-Item -Force
Get-ChildItem crates, docs -Recurse -Filter "*.bak" -File | Remove-Item -Force
foreach ($d in "out","out_s","out_p","out_t","out_bisect") { if (Test-Path $d) { Remove-Item $d -Recurse -Force } }

# 4) .gitignore
$gi = if (Test-Path .gitignore) { Read-Src .gitignore } else { "" }
foreach ($l in "out*/","*.bak","*.log","candidates.txt","extract.txt","hooks.txt") {
  if ($gi -notmatch "(?m)^$([regex]::Escape($l))\s*$") { $gi = $gi.TrimEnd() + "`n$l`n" }
}
[IO.File]::WriteAllText((Join-Path (Get-Location).Path ".gitignore"), $gi, $enc)

# 5) STATUS.md
$p = "docs\STATUS.md"
$t = Read-Src $p
$t = [regex]::Replace($t, '(?m)^Ultimo aggiornamento:.*$', 'Ultimo aggiornamento: 01/12/2026 (build OK; test mirati forma-kernel `field`, m57 e m58 verdi; suite completa non rieseguita; patch stack e perf meshing applicate)')
if ($t -notmatch "Collo di bottiglia corpo") {
  $add = @'

- **Collo di bottiglia `make_body_organic` (01/12/2026)**: 120 s e 725k triangoli con 1 operazione ripiegata sul BSP (`I9901`) e mesh non chiusa (33.532 boundary edge). Il ripiego per singola operazione e' in `forma-kernel-manifold/src/lib.rs` (contatori `fallback_ops`); da risolvere con M-45 (booleane multi-regione in Manifold). Testa completa: 33 s, di cui ~19 s di meshing. Leve non ancora misurate: `cell` del corpo piu' grossa, `adaptive_curvature` solo dove serve.
- **Robustezza non completata**: test di regressione con stack da 1 MB da scrivere; `stacker` e limite di profondita' solo su `Sdf::from_ir_cached` (non su parser, resolver, typeck, evaluator); `from_ir_cached` clona `Sdf` in profondita' (usare `Arc<Sdf>`); manca un budget di tempo/triangoli in `[limits]` con diagnostico `E5xxx` (oggi solo `MAX_REFINE_TRIS` = 3M e `--timeout` del CLI); l'animazione di `forma build` non annuncia ancora le fasi delle booleane Manifold/BSP.
'@
  $t = $t.TrimEnd() + "`n" + $add
}
[IO.File]::WriteAllText((Resolve-Path $p), $t, $enc)

# 6) Commit
git add -A
git commit -m "fix(cli,kernel): stack da 256 MB, limite profondita' campi, meshing parallelo, UI di avanzamento e --timeout" -m "Thread principale con stack 256 MB e pool rayon 64 MB; from_ir_cached con limite 4096 e stacker; griglia SDF e refine_mesh_adaptive paralleli (risultato identico); tetto MAX_REFINE_TRIS; forma build con barra animata, --no-ui e --timeout; esempio bomb_devil_funko.forma; STATUS.md aggiornato con il debito aperto (corpo 120 s, M-45)."
git status --short
git log --oneline -3