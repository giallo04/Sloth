# Rigenera la sezione "## 12." di docs\language.md dal registro dei builtin.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot -Parent)
$tmp = Join-Path $env:TEMP 'forma_builtins.json'
cmd /c "cargo run -q -p forma-cli -- builtins --json > `"$tmp`" 2>nul"
$raw = [IO.File]::ReadAllText($tmp, [Text.Encoding]::UTF8)
$j = $raw | ConvertFrom-Json
$list = @(if ($j.builtins) { $j.builtins } else { $j })
if ($list.Count -lt 100) { throw "registro vuoto o troppo corto: $($list.Count) (json: $($raw.Length) caratteri, inizio: $($raw.Substring(0, [Math]::Min(80, $raw.Length))))" }

$sb = New-Object Text.StringBuilder
[void]$sb.AppendLine("## 12. Reference dei builtin (generata)")
[void]$sb.AppendLine()
[void]$sb.AppendLine("Generata da ``forma builtins --json`` con ``scripts\gen-language-ref.ps1``: **non modificare a mano**. Il registro ha $($list.Count) builtin. Per esempi e per modulo: ``forma docs [--topic ...]``.")
[void]$sb.AppendLine()
foreach ($g in ($list | Group-Object module | Sort-Object Name)) {
  [void]$sb.AppendLine("### $($g.Name)")
  [void]$sb.AppendLine()
  [void]$sb.AppendLine('```text')
  foreach ($b in ($g.Group | Sort-Object name)) {
    [void]$sb.AppendLine($b.signature)
    if ($b.doc) { [void]$sb.AppendLine("    " + ($b.doc -replace "\s+", " ").Trim()) }
  }
  [void]$sb.AppendLine('```')
  [void]$sb.AppendLine()
}

$f = Join-Path (Get-Location) 'docs\language.md'
$t = [IO.File]::ReadAllText($f, [Text.Encoding]::UTF8)
$i = $t.IndexOf("`n## 12.")
if ($i -lt 0) { throw "sezione 12 non trovata" }
$new = $t.Substring(0, $i).TrimEnd() + "`n`n" + ($sb.ToString() -replace "`r`n", "`n").TrimEnd() + "`n"
[IO.File]::WriteAllText($f, $new, (New-Object Text.UTF8Encoding $false))
"language.md: sezione 12 rigenerata ($($list.Count) builtin, $(($new.Length/4) -as [int]) token circa)"