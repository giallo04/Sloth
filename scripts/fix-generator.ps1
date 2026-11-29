# scripts\fix-generator.ps1
$ErrorActionPreference = 'Continue'
$root = (& git rev-parse --show-toplevel).Trim()
Set-Location $root

$gen = @'
# Rigenera docs\reference.md dal registro dei builtin.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)
$tmp = Join-Path $env:TEMP 'forma_builtins.json'
cmd /c "cargo run -q -p forma-cli -- builtins --json > `"$tmp`" 2>nul"
$raw = [IO.File]::ReadAllText($tmp, [Text.Encoding]::UTF8)
$j = $raw | ConvertFrom-Json
$list = @(if ($j.builtins) { $j.builtins } else { $j })
if ($list.Count -lt 100) { throw "registro vuoto o troppo corto: $($list.Count) (json: $($raw.Length) caratteri, inizio: $($raw.Substring(0, [Math]::Min(80, $raw.Length))))" }

$sb = New-Object Text.StringBuilder
[void]$sb.AppendLine("# Forma: reference dei builtin (generata)")
[void]$sb.AppendLine()
[void]$sb.AppendLine("Generata da ``forma builtins --json`` con ``scripts\gen-language-ref.ps1``: **non modificare a mano**. Il registro ha $($list.Count) builtin. Per esempi e per modulo: ``forma docs [--topic ...]``.")
[void]$sb.AppendLine()
foreach ($g in ($list | Group-Object module | Sort-Object Name)) {
  [void]$sb.AppendLine("## $($g.Name)")
  [void]$sb.AppendLine()
  [void]$sb.AppendLine('```text')
  foreach ($b in ($g.Group | Sort-Object name)) {
    [void]$sb.AppendLine($b.signature)
    if ($b.doc) { [void]$sb.AppendLine("    " + ($b.doc -replace "\s+", " ").Trim()) }
  }
  [void]$sb.AppendLine('```')
  [void]$sb.AppendLine()
}

$f = Join-Path (Get-Location) 'docs\reference.md'
$new = ($sb.ToString() -replace "`r`n", "`n").TrimEnd() + "`n"
[IO.File]::WriteAllText($f, $new, (New-Object Text.UTF8Encoding $false))
"reference.md rigenerata ($($list.Count) builtin, $(($new.Length/4) -as [int]) token circa)"
'@
[IO.File]::WriteAllText((Join-Path $root 'scripts\gen-language-ref.ps1'), $gen, (New-Object System.Text.UTF8Encoding($false)))

# rigenera e confronta con il file attuale
powershell -ExecutionPolicy Bypass -File .\scripts\gen-language-ref.ps1
"`n--- differenze di reference.md (atteso: nessuna) ---"
git diff --stat -- docs/reference.md
git diff --ignore-all-space --ignore-cr-at-eol -- docs/reference.md | Select-Object -First 30

# test dei blocchi forma (stderr di cargo non deve fermare lo script)
"`n--- test m37 ---"
cargo test -p forma-core --test p0_pipeline m37 2>&1 | ForEach-Object { "$_" } | Select-Object -Last 12
"exit test: $LASTEXITCODE"