<#
.SYNOPSIS
  Renders docs/diagrams/*.puml to docs/img/<name>.svg (light) and <name>-dark.svg (dark).
.PARAMETER Check
  Render to a temp folder and fail if the committed SVGs differ (for CI).
.NOTES
  Needs Java 11+. PlantUML (pinned) is downloaded to tools/ on first use, or set PLANTUML_JAR.
  Graphviz is not needed: diagrams use the built-in smetana layout.
#>
param([switch]$Check)
$ErrorActionPreference = 'Stop'
$root    = Split-Path $PSScriptRoot -Parent
$version = '1.2024.7'
$jar     = if ($env:PLANTUML_JAR) { $env:PLANTUML_JAR } else { Join-Path $root "tools\plantuml-$version.jar" }

if (-not (Get-Command java -ErrorAction SilentlyContinue)) { throw 'java not found in PATH' }
if (-not (Test-Path $jar)) {
    if ($env:PLANTUML_JAR) { throw "PLANTUML_JAR not found: $jar" }
    $url = "https://github.com/plantuml/plantuml/releases/download/v$version/plantuml-$version.jar"
    Write-Host "Downloading PlantUML $version"
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
    New-Item -ItemType Directory -Force (Split-Path $jar -Parent) | Out-Null
    Invoke-WebRequest $url -OutFile $jar -UseBasicParsing
}

$src = Join-Path $root 'docs\diagrams'
$img = Join-Path $root 'docs\img'
$tmp = Join-Path ([IO.Path]::GetTempPath()) ('sloth-diagrams-' + [guid]::NewGuid().ToString('N'))
$stale = @()
try {
    foreach ($puml in Get-ChildItem $src -Filter *.puml | Sort-Object Name) {
        foreach ($v in @(@{ Suffix = ''; Defs = @() }, @{ Suffix = '-dark'; Defs = @('-DDARK=1') })) {
            $target = $puml.BaseName + $v.Suffix + '.svg'
            $dir = Join-Path $tmp ($puml.BaseName + $v.Suffix)
            New-Item -ItemType Directory -Force $dir | Out-Null
            $jargs = @('-jar', $jar, '-tsvg', '-charset', 'UTF-8', '-o', $dir) + $v.Defs + @($puml.FullName)
            $ErrorActionPreference = 'Continue'
            & java @jargs
            $code = $LASTEXITCODE
            $ErrorActionPreference = 'Stop'
            $svg = Get-ChildItem $dir -Filter *.svg | Select-Object -First 1
            if ($code -ne 0 -or -not $svg) { throw "PlantUML failed on $($puml.Name) ($target)" }
            $dest = Join-Path $img $target
            if ($Check) {
                if (-not (Test-Path $dest) -or (Get-FileHash $dest).Hash -ne (Get-FileHash $svg.FullName).Hash) { $stale += $target }
            } else {
                Copy-Item $svg.FullName $dest -Force
                Write-Host "docs/img/$target"
            }
        }
    }
} finally {
    Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
}
if ($Check) {
    if ($stale) { Write-Host "Stale or missing SVGs: $($stale -join ', '). Run scripts/render_diagrams.ps1." -ForegroundColor Red; exit 1 }
    Write-Host 'Diagrams up to date.' -ForegroundColor Green
}