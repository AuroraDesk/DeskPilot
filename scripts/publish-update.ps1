param(
  [string]$Version = "",
  [string]$Notes = "",
  [switch]$SkipBuild,
  [switch]$SkipTests
)

$ErrorActionPreference = "Stop"
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$utf8 = New-Object System.Text.UTF8Encoding($false)
function Read-Text([string]$p) { [IO.File]::ReadAllText($p, [Text.Encoding]::UTF8) }
function Write-Text([string]$p, [string]$t) { [IO.File]::WriteAllText($p, $t, $utf8) }
function Replace-Once([string]$text, [string]$pattern, [string]$replacement) {
  $rx = New-Object System.Text.RegularExpressions.Regex($pattern)
  if (-not $rx.IsMatch($text)) { return $text }
  return $rx.Replace($text, $replacement, 1)
}

$cargoPath = Join-Path $root "src-tauri\Cargo.toml"
$confPath = Join-Path $root "src-tauri\tauri.conf.json"
$readmePath = Join-Path $root "README.md"
$changelogPath = Join-Path $root "CHANGELOG.md"

$cargo = Read-Text $cargoPath
if (-not $Version) {
  if ($cargo -match '(?m)^version\s*=\s*"([^"]+)"') { $Version = $Matches[1] } else { throw "Cannot read version from src-tauri/Cargo.toml" }
}

# Keep all version mentions in sync.
$cargo = Replace-Once $cargo '(?m)^version\s*=\s*"[^"]+"' "version = `"$Version`""
Write-Text $cargoPath $cargo
$conf = Read-Text $confPath
$conf = Replace-Once $conf '"version"\s*:\s*"[^"]+"' "`"version`": `"$Version`""
Write-Text $confPath $conf
if (Test-Path $readmePath) {
  $readme = Read-Text $readmePath
  $readme = Replace-Once $readme '\*\*\u0412\u0435\u0440\u0441\u0438\u044f:\*\*\s*[0-9][0-9A-Za-z.\-]*' "**Версия:** $Version"
  Write-Text $readmePath $readme
}

if (-not $Notes -and (Test-Path $changelogPath)) {
  $cl = Read-Text $changelogPath
  $pat = "(?ms)^## \[$([regex]::Escape($Version))\][^\r\n]*\r?\n(.*?)(?=^## \[|\z)"
  $m = [regex]::Match($cl, $pat)
  if ($m.Success) {
    $Notes = $m.Groups[1].Value.Trim()
    if ($Notes.Length -gt 5000) { $Notes = $Notes.Substring(0, 5000).Trim() + "..." }
  }
}
if (-not $Notes) { $Notes = "DeskPilot $Version" }
if ($Notes -notmatch '^DeskPilot\s') { $Notes = "DeskPilot $Version`n`n$Notes" }

if (-not $SkipTests) {
  & cargo test --release --lib
  if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }
}
if (-not $SkipBuild) {
  & cargo build --release --bin deskpilot
  if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
}

$global:LASTEXITCODE = 0
& (Join-Path $PSScriptRoot "make-update-manifest.ps1") -Version $Version -Notes $Notes -SkipBuild
if (-not $? -or -not (Test-Path -LiteralPath (Join-Path $root "dist\update\latest.json"))) { throw "manifest generation failed" }

$git = Join-Path $root ".mingit\cmd\git.exe"
if (-not (Test-Path -LiteralPath $git)) { $git = "git" }
$tag = "v$Version"
$dist = Join-Path $root "dist"

# Commit and push sources.
& $git add -A
$st = & $git status --porcelain
if ($st) {
  & $git commit -m "release: v$Version - desktop boxes: drag and drop between boxes, tabs, docking, performance"
  if ($LASTEXITCODE -ne 0) { throw "git commit failed" }
} else {
  Write-Host "No source changes to commit."
}
$hasTag = & $git tag --list $tag
if (-not $hasTag) {
  & $git tag $tag
  if ($LASTEXITCODE -ne 0) { throw "git tag failed" }
}
$oldEap = $ErrorActionPreference
$ErrorActionPreference = "Continue"
& $git push origin main 2>&1 | ForEach-Object { Write-Host "$_" }
$pushCode = $LASTEXITCODE
if ($pushCode -eq 0) {
  & $git push origin $tag 2>&1 | ForEach-Object { Write-Host "$_" }
  $pushCode = $LASTEXITCODE
}
$ErrorActionPreference = $oldEap
if ($pushCode -ne 0) { throw "git push failed" }

# Build extra release assets (after the commit so the source archive matches the tag).
$stage = Join-Path $dist "DeskPilot-$Version-windows-x64"
if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
New-Item -ItemType Directory -Force -Path $stage | Out-Null
Copy-Item -LiteralPath (Join-Path $root "target\release\deskpilot.exe") -Destination $stage -Force
$cli = Join-Path $root "target\release\deskpilot-cli.exe"
if (Test-Path -LiteralPath $cli) { Copy-Item -LiteralPath $cli -Destination $stage -Force }
Copy-Item -LiteralPath (Join-Path $root "LICENSE") -Destination $stage -Force
Copy-Item -LiteralPath (Join-Path $root "README.md") -Destination $stage -Force
$winZip = Join-Path $dist "DeskPilot-$Version-windows-x64.zip"
if (Test-Path -LiteralPath $winZip) { Remove-Item -LiteralPath $winZip -Force }
Compress-Archive -Path $stage -DestinationPath $winZip -CompressionLevel Optimal
$srcZip = Join-Path $dist "DeskPilot-$Version-source.zip"
if (Test-Path -LiteralPath $srcZip) { Remove-Item -LiteralPath $srcZip -Force }
$oldEap = $ErrorActionPreference
$ErrorActionPreference = "Continue"
& $git archive --format=zip "--prefix=DeskPilot-$Version/" -o $srcZip HEAD
$archCode = $LASTEXITCODE
$ErrorActionPreference = $oldEap
if ($archCode -ne 0) { Write-Host "WARN: git archive failed, source zip skipped"; $srcZip = "" }

# GitHub token from env or stored Git credentials.
$token = $env:GITHUB_TOKEN
if (-not $token) {
  $oldEap = $ErrorActionPreference
  $ErrorActionPreference = "Continue"
  try { $credOut = "protocol=https`nhost=github.com`n`n" | & $git credential fill 2>&1 } finally { $ErrorActionPreference = $oldEap }
  $line = @($credOut) | Where-Object { "$_" -match '^password=' } | Select-Object -First 1
  if ($line) { $token = ("$line").Substring(9) }
}
if (-not $token) { throw "No GitHub token found. Set GITHUB_TOKEN or store credentials for github.com in Git Credential Manager." }
$headers = @{ Authorization = "Bearer $token"; Accept = "application/vnd.github+json"; "User-Agent" = "DeskPilot-Release" }
$repoApi = "https://api.github.com/repos/AuroraDesk/DeskPilot"

$release = $null
try { $release = Invoke-RestMethod -Uri "$repoApi/releases/tags/$tag" -Headers $headers -ErrorAction Stop } catch { $release = $null }
if (-not $release) {
  $payload = @{ tag_name = $tag; name = "DeskPilot $Version"; body = $Notes; draft = $false; prerelease = $false; target_commitish = "main" } | ConvertTo-Json -Depth 4
  $release = Invoke-RestMethod -Method Post -Uri "$repoApi/releases" -Headers $headers -ContentType "application/json; charset=utf-8" -Body ([Text.Encoding]::UTF8.GetBytes($payload))
  Write-Host "Created release $tag (id=$($release.id))"
} else {
  Write-Host "Release $tag already exists (id=$($release.id)), updating assets"
}

$assets = @(
  @{ name = "deskpilot.exe"; path = (Join-Path $dist "update\deskpilot.exe") },
  @{ name = "latest.json"; path = (Join-Path $dist "update\latest.json") },
  @{ name = "DeskPilot-$Version-windows-x64.zip"; path = $winZip }
)
if ($srcZip -and (Test-Path -LiteralPath $srcZip)) { $assets += @{ name = "DeskPilot-$Version-source.zip"; path = $srcZip } }

foreach ($a in $assets) {
  $assetName = $a.name
  $assetPath = $a.path
  if (-not (Test-Path -LiteralPath $assetPath)) { Write-Host "WARN: skip missing asset $assetName"; continue }
  $existing = @($release.assets) | Where-Object { $_.name -eq $assetName } | Select-Object -First 1
  if ($existing) {
    Invoke-RestMethod -Method Delete -Uri "$repoApi/releases/assets/$($existing.id)" -Headers $headers | Out-Null
    Start-Sleep -Milliseconds 700
  }
  $uploadUrl = "https://uploads.github.com/repos/AuroraDesk/DeskPilot/releases/$($release.id)/assets?name=$([uri]::EscapeDataString($assetName))"
  $up = Invoke-RestMethod -Method Post -Uri $uploadUrl -Headers $headers -ContentType "application/octet-stream" -InFile $assetPath -TimeoutSec 900
  Write-Host ("uploaded: {0} ({1} bytes)" -f $up.name, $up.size)
}
Write-Host "Published DeskPilot $Version -> https://github.com/AuroraDesk/DeskPilot/releases/tag/$tag"
