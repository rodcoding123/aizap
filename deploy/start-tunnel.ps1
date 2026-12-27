<#
.SYNOPSIS
  Starts AIZap Hub + Super-Daemon with Bearer token authentication and exposes it for mobile/remote access
  via Cloudflare Tunnel (`cloudflared`) or Tailscale.
#>
param(
  [string]$Domain = "local.aizap",
  [string]$RelayUrl = "",
  [string]$AuthToken = ""
)

$ErrorActionPreference = "Stop"
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
$Bin = Join-Path $RepoRoot "target\release\aizap.exe"
if (-not (Test-Path $Bin)) {
  $Bin = Join-Path $RepoRoot "target\debug\aizap.exe"
}
if (-not (Test-Path $Bin)) {
  throw "Binary not found. Run: cargo build --release -p aizap-cli"
}

if (-not $AuthToken) {
  $AuthToken = (& $Bin token).Trim()
}

Write-Host "`n=== AIZap Online / Mobile Access ===" -ForegroundColor Green
Write-Host "Token de Acesso : $AuthToken" -ForegroundColor Yellow
Write-Host "URL Local       : http://127.0.0.1:4242/?token=$AuthToken" -ForegroundColor Cyan

$hubArgs = @("hub", "--bind", "127.0.0.1:4242", "--domain", $Domain, "--data-dir", (Join-Path $RepoRoot "data"), "--web-dir", (Join-Path $RepoRoot "apps\web\dist"), "--auth-token", $AuthToken)
if ($RelayUrl) {
  $hubArgs += @("--relay-url", $RelayUrl)
}

$hubProc = Start-Process -FilePath $Bin -ArgumentList $hubArgs -PassThru -NoNewWindow
Start-Sleep -Seconds 1
$daemonProc = Start-Process -FilePath $Bin -ArgumentList @("daemon", "--hub-url", "http://127.0.0.1:4242", "--auth-token", $AuthToken) -PassThru -NoNewWindow

try {
  $cf = Get-Command cloudflared -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Source
  if (-not $cf -and (Test-Path "D:\Dev\ai-storage\bin\cloudflared.exe")) {
    $cf = "D:\Dev\ai-storage\bin\cloudflared.exe"
  }
  if ($cf) {
    Write-Host "`nIniciando Cloudflare Quick Tunnel... adicione '/?token=$AuthToken' na URL gerada abaixo para parear seu celular!" -ForegroundColor Green
    & $cf tunnel --url http://127.0.0.1:4242
  } else {
    Write-Host "`n'cloudflared' nao encontrado. Instale com 'winget install Cloudflare.cloudflared' ou acesse via Tailscale." -ForegroundColor Yellow
    Write-Host "Pressione Ctrl+C para encerrar Hub + Daemon."
    Wait-Process -Id $hubProc.Id
  }
} finally {
  if ($daemonProc -and -not $daemonProc.HasExited) { Stop-Process -Id $daemonProc.Id -Force }
  if ($hubProc -and -not $hubProc.HasExited) { Stop-Process -Id $hubProc.Id -Force }
}
