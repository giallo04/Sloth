# Rigenera docs\reference.md dal registro dei builtin.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)
$tmp = Join-Path $env:TEMP 'sloth_builtins.json'
cmd /c "cargo run -q -p sloth-cli -- builtins --json > `"$tmp`" 2>nul"
$raw = [IO.File]::ReadAllText($tmp, [Text.Encoding]::UTF8)
$j = $raw | ConvertFrom-Json
$list = @(if ($j.builtins) { $j.builtins } else { $j })
if ($list.Count -lt 100) { throw "registro vuoto o troppo corto: $($list.Count) (json: $($raw.Length) caratteri, inizio: $($raw.Substring(0, [Math]::Min(80, $raw.Length))))" }

$sb = New-Object Text.StringBuilder
[void]$sb.AppendLine("# Sloth: reference dei builtin (generata)")
[void]$sb.AppendLine()
[void]$sb.AppendLine("Generata da ``sloth builtins --json`` con ``scripts\gen-language-ref.ps1``: **non modificare a mano**. Il registro ha $($list.Count) builtin. Per esempi e per modulo: ``sloth docs [--topic ...]``.")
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