param(
  [string]$Version = "",
  [string]$Notes = "",
  [string]$BaseUrl = "",
  [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not $Version) {
  $manifest = Get-Content (Join-Path $root "src-tauri\Cargo.toml") -Raw -Encoding UTF8
  if ($manifest -match '(?m)^version\s*=\s*"([^"]+)"') {
    $Version = $Matches[1]
  } else {
    throw "Could not read version from src-tauri/Cargo.toml"
  }
}

if (-not $Notes) {
  $Notes = "DeskPilot $Version"
}
if (-not $BaseUrl) {
  $BaseUrl = "https://github.com/AuroraDesk/DeskPilot/releases/download/v$Version"
}
$BaseUrl = $BaseUrl.TrimEnd("/")

if (-not $SkipBuild) {
  & cargo build --release
  if ($LASTEXITCODE -ne 0) {
    throw "cargo build --release failed"
  }
}

$exe = Join-Path $root "target\release\deskpilot.exe"
if (-not (Test-Path -LiteralPath $exe)) {
  throw "Release binary not found: $exe"
}

$out = Join-Path $root "dist\update"
New-Item -ItemType Directory -Force -Path $out | Out-Null
$outExe = Join-Path $out "deskpilot.exe"
Copy-Item -LiteralPath $exe -Destination $outExe -Force

$hash = (Get-FileHash -LiteralPath $outExe -Algorithm SHA256).Hash.ToLowerInvariant()
$obj = [ordered]@{
  version  = $Version
  notes    = $Notes
  pub_date = [DateTime]::UtcNow.ToString("yyyy-MM-ddTHH:mm:ssZ")
  url      = "$BaseUrl/deskpilot.exe"
  sha256   = $hash
}
$json = $obj | ConvertTo-Json -Depth 4
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
[IO.File]::WriteAllText((Join-Path $out "latest.json"), $json, $utf8NoBom)

Write-Host "Update files ready: $out"
Write-Host "version: $Version"
Write-Host "sha256:  $hash"
Write-Host "url:     $BaseUrl/deskpilot.exe"
Write-Host "Upload deskpilot.exe and latest.json to the release assets (or any HTTPS host)."
