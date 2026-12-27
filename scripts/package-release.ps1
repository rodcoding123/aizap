<#
.SYNOPSIS
  Packages optimized release binaries (aizap.exe + aizap-desktop.exe), built Web UI,
  example config, and SHA-256 checksums into D:\Dev\outfight\AIZap\dist-release\.
#>
$ErrorActionPreference = "Stop"
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$OutDir = Join-Path $RepoRoot "dist-release"

if (Test-Path $OutDir) { Remove-Item -Recurse -Force $OutDir }
New-Item -ItemType Directory -Force -Path $OutDir, (Join-Path $OutDir "web") | Out-Null

Copy-Item (Join-Path $RepoRoot "target\release\aizap.exe") $OutDir
Copy-Item (Join-Path $RepoRoot "target\release\aizap-desktop.exe") $OutDir
Copy-Item -Recurse (Join-Path $RepoRoot "apps\web\dist\*") (Join-Path $OutDir "web")
Copy-Item (Join-Path $RepoRoot "aizap.example.toml") $OutDir
Copy-Item (Join-Path $RepoRoot "README.md") $OutDir
Copy-Item (Join-Path $RepoRoot "LICENSE") $OutDir

$hashes = Get-ChildItem -File $OutDir | ForEach-Object {
  $h = (Get-FileHash -Algorithm SHA256 $_.FullName).Hash.ToLower()
  "$h  $($_.Name)"
}
$hashes | Set-Content (Join-Path $OutDir "SHA256SUMS.txt")
Write-Host "Release bundle ready at: $OutDir" -ForegroundColor Green
Get-ChildItem $OutDir | Format-Table Name, Length -AutoSize
