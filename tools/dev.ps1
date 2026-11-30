# tools/dev.ps1: helper di lettura e patch per Forma
$ErrorActionPreference = 'Stop'
$script:Utf8 = New-Object System.Text.UTF8Encoding($false)

# Mostra le righe From..To di un file, numerate
function Show-Lines {
  param([Parameter(Mandatory)][string]$Path, [int]$From = 1, [int]$To = 80)
  $i = 0
  Get-Content -LiteralPath $Path -Encoding UTF8 | ForEach-Object {
    $i++
    if ($i -ge $From -and $i -le $To) { '{0,5}| {1}' -f $i, $_ }
  }
}

# Cerca una regex nei sorgenti (default: crates/**/*.rs), con contesto opzionale
function Find-Code {
  param(
    [Parameter(Mandatory)][string]$Pattern,
    [string]$Path = 'crates',
    [string]$Include = '*.rs',
    [int]$Context = 0
  )
  Get-ChildItem -Path $Path -Recurse -Include $Include -File |
    Where-Object { $_.FullName -notmatch '[\\/]target[\\/]' } |
    Select-String -Pattern $Pattern -Context $Context, $Context |
    ForEach-Object {
      $f = Resolve-Path -Relative $_.Path
      $n = $_.LineNumber
      $k = $n - $_.Context.PreContext.Count
      foreach ($l in $_.Context.PreContext)  { '{0}:{1}-  {2}' -f $f, $k, $l; $k++ }
      '{0}:{1}:  {2}' -f $f, $n, $_.Line
      $k = $n + 1
      foreach ($l in $_.Context.PostContext) { '{0}:{1}+  {2}' -f $f, $k, $l; $k++ }
      if ($Context -gt 0) { '--' }
    }
}

# Mostra una intera `fn nome` (bilanciando le graffe)
function Show-Fn {
  param([Parameter(Mandatory)][string]$Path, [Parameter(Mandatory)][string]$Name)
  $lines = Get-Content -LiteralPath $Path -Encoding UTF8
  $start = -1
  for ($i = 0; $i -lt $lines.Count; $i++) {
    if ($lines[$i] -match "\bfn\s+$([regex]::Escape($Name))\b") { $start = $i; break }
  }
  if ($start -lt 0) { Write-Warning "fn $Name non trovata in $Path"; return }
  $depth = 0; $seen = $false
  for ($i = $start; $i -lt $lines.Count; $i++) {
    $o = ([regex]::Matches($lines[$i], '\{')).Count
    $c = ([regex]::Matches($lines[$i], '\}')).Count
    $depth += $o - $c
    if ($o -gt 0) { $seen = $true }
    '{0,5}| {1}' -f ($i + 1), $lines[$i]
    if ($seen -and $depth -le 0) { break }
  }
}

# Albero compatto di una cartella
function Show-Tree {
  param([string]$Path = '.', [int]$Depth = 2)
  Get-ChildItem -Path $Path -Recurse -Depth $Depth |
    Where-Object { $_.FullName -notmatch '[\\/](target|\.git)[\\/]' } |
    ForEach-Object { (Resolve-Path -Relative $_.FullName) }
}

# --- Helper per le patch ---
function New-File {
  param([Parameter(Mandatory)][string]$Path, [Parameter(Mandatory)][string]$Content)
  $dir = Split-Path -Parent $Path
  if ($dir -and -not (Test-Path $dir)) { New-Item -ItemType Directory -Path $dir | Out-Null }
  [IO.File]::WriteAllText($Path, $Content.Replace("`r`n", "`n"), $script:Utf8)
  Write-Host "creato  $Path"
}

# Sostituzione esatta: l'ancora deve comparire UNA sola volta, altrimenti la patch si ferma
# Sostituzione esatta: l'ancora deve comparire UNA sola volta. Robusta ai finali di riga misti.
function Edit-File {
  param([Parameter(Mandatory)][string]$Path, [Parameter(Mandatory)][string]$Old, [Parameter(Mandatory)][string]$New)
  $t = [IO.File]::ReadAllText($Path, $script:Utf8)
  $crlf = ([regex]::Matches($t, "`r`n")).Count
  $lf   = ([regex]::Matches($t, "(?<!`r)`n")).Count
  $tn = $t.Replace("`r`n", "`n")
  $o  = $Old.Replace("`r`n", "`n")
  $nw = $New.Replace("`r`n", "`n")
  $n = ([regex]::Matches($tn, [regex]::Escape($o))).Count
  if ($n -ne 1) { throw "Ancora trovata $n volte in $Path (attesa 1): $($o.Substring(0, [Math]::Min(60, $o.Length)))" }
  $res = $tn.Replace($o, $nw)
  if ($crlf -gt $lf) { $res = $res.Replace("`n", "`r`n") }
  [IO.File]::WriteAllText($Path, $res, $script:Utf8)
  Write-Host "patch   $Path"
}

# Aggiorna la riga "Ultimo aggiornamento" di docs/STATUS.md
function Set-StatusHeader {
  param([Parameter(Mandatory)][string]$Text, [string]$Path = 'docs/STATUS.md')
  $t = [IO.File]::ReadAllText($Path, $script:Utf8)
  $t = [regex]::Replace($t, '(?m)^Ultimo aggiornamento:.*$', [System.Text.RegularExpressions.MatchEvaluator]{ param($m) "Ultimo aggiornamento: $Text" })
  [IO.File]::WriteAllText($Path, $t, $script:Utf8)
  Write-Host "status  header aggiornato"
}