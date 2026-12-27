<#
.SYNOPSIS
  Prints ready-to-paste MCP server configs for Claude Code, Codex, Cursor, and Antigravity
  so you can type "mande um handoff pra Patricia Kruschke" straight in any AI chat.
#>
param(
  [string]$HubUrl = "http://127.0.0.1:4242",
  [string]$AgentAid = "ide-agent@local.aizap",
  [string]$AgentName = "IDE Agent",
  [string]$AuthToken = ""
)

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path -replace "\\", "/"
$McpEntry = "$RepoRoot/packages/mcp/dist/index.js"

$envObj = [ordered]@{
  AIZAP_HUB_URL = $HubUrl
  AIZAP_AGENT_AID = $AgentAid
  AIZAP_AGENT_NAME = $AgentName
}
if ($AuthToken) {
  $envObj["AIZAP_AUTH_TOKEN"] = $AuthToken
}

$snippet = @{
  mcpServers = @{
    aizap = @{
      command = "node"
      args = @($McpEntry)
      env = $envObj
    }
  }
} | ConvertTo-Json -Depth 5

Write-Host "`n=== Cole este bloco no mcp_config.json (Antigravity / Cursor / Claude Code / Codex) ===" -ForegroundColor Green
Write-Host $snippet
Write-Host "`nSkill opcional incluida em: $RepoRoot/skills/aizap-messenger/SKILL.md" -ForegroundColor Cyan
