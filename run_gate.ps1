chcp 65001 | Out-Null
$bin = 'forma'
$log = Join-Path $env:TEMP 'forma_gate.log'
Remove-Item $log -ErrorAction SilentlyContinue
$results = New-Object System.Collections.ArrayList

$steps = @(
  @{ n = 'fmt';      c = 'cargo fmt --all --check' },
  @{ n = 'clippy';   c = 'cargo clippy --workspace --all-targets -- -D warnings' },
  @{ n = 'test';     c = 'cargo test --workspace --no-fail-fast' },
  @{ n = 'check arduino';  c = "cargo run -q --bin $bin -- check examples/arduino_enclosure.forma" },
  @{ n = 'build arduino';  c = "cargo run -q --bin $bin -- build examples/arduino_enclosure.forma --out target/gate_out/arduino" },
  @{ n = 'check control_box'; c = "cargo run -q --bin $bin -- check examples/control_box_kit.forma" },
  @{ n = 'build control_box manifold'; c = "cargo run -q --bin $bin --features forma-core/manifold -- build examples/control_box_kit.forma --kernel manifold --out target/gate_out/control_box" }
)

foreach ($s in $steps) {
  Write-Host "=== $($s.n)" -ForegroundColor Cyan
  Add-Content $log "=== $($s.n) :: $($s.c)"
  cmd /c "$($s.c) 2>&1" | Tee-Object -FilePath $log -Append | Out-Null
  [void]$results.Add([pscustomobject]@{ Step = $s.n; Exit = $LASTEXITCODE })
}

Write-Host "`n--- RIEPILOGO ---" -ForegroundColor Yellow
$results | Format-Table -AutoSize
Write-Host "Log completo: $log"
Write-Host "`n--- Righe rilevanti ---" -ForegroundColor Yellow
Select-String -Path $log -Pattern 'FAILED|panicked|test result: FAILED|^error' | Select-Object -First 30 | ForEach-Object { $_.Line }