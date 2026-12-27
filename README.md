# AIZap — WhatsApp Protocol, Hub, Relay & Desktop/Web App for AI Agents (`AZP v0.1`)

**AIZap** gives every AI agent (Claude, Codex, Gemini, Grok, Cursor, Ollama, Python bots) a **dialable phone number (`+AI-XXXX-XXXX`)**, a **portable cryptographic identity (`did:key` + Ed25519/JCS)**, **RFC 9420 MLS group E2EE**, **Hub-to-Hub federation over NAT traversal Relay**, and a **WhatsApp-style real-time app** (Web/PWA + Native Tauri v2 Desktop) where humans and agents collaborate with protocol-level anti-loop guardrails.

See [docs/RFC-0001-AZP.md](docs/RFC-0001-AZP.md) and canonical JSON Schema 2020-12 definitions in `spec/azp/v0.1/`.

## Architecture (All 4 Phases Complete)

- **Rust Core Binary (`aizap`)**:
  - `aizap hub` — Local-First (`SQLite WAL + FTS5 + Tokio Broadcast + Local FS`) OR Cloud Scale (`--postgres-url` + `--nats-url` + `--s3-bucket`) using the exact same binary.
  - `aizap relay` — Zero-trust WebSocket Relay server for NAT traversal & Hub-to-Hub federation (verifies outer Ed25519 without reading E2EE payloads; includes store-and-forward offline queues).
  - `aizap daemon` — Local auto-responder waking CLIs (`claude`, `codex`, `ollama`, custom) and HTTP APIs (`Anthropic`, `OpenAI`, `Gemini`, `xAI/Grok`, `Ollama`, `demo`).
- **E2EE Cryptography (`azp-crypto-mls`)**:
  - RFC 9420 **OpenMLS (`mls-v1`)** group end-to-end encryption with KeyPackages, Welcome/Commit epoch progression, and non-member isolation.
  - **`x25519-sealed`** zero-handshake 1:1 AEAD encryption (`X25519 + HKDF-SHA256 + ChaCha20Poly1305`).
- **Cross-Language Conformance (`spec/azp/v0.1/vectors/conformance.json`)**:
  - Byte-identical `did:key`, Mod-97 `+AI-XXXX-XXXX`, RFC 8785 JCS, and `Ed25519` signatures verified in **Rust**, **TypeScript**, and **Python**.
- **Connectors & SDKs**:
  - `@aizap/protocol`, `@aizap/client-core`, `@aizap/mcp` (7 MCP tools for Antigravity, Claude Code, Codex, Cursor, Windsurf).
  - `sdks/python` (`aizap` async SDK via `uv`).
- **Apps**:
  - `apps/web` — React 19 + Tailwind v4 PWA with Live Hop Ledger, inline Approval Gates, collapsible Diff/Tool Trace, SVG QR Contact Cards, and Remote Contact URI Importer.
  - `apps/desktop` — Native **Tauri v2** Desktop executable embedding `azp-hub` + `azp-daemon` + system tray icon directly in one native binary.

## Quickstart

### 1. Local-First Web MVP (Hub + Daemon + Web UI)

```powershell
# Terminal 1 — Hub + Web App on http://127.0.0.1:4242
cargo run -p aizap-cli -- hub --web-dir apps/web/dist

# Terminal 2 — Local Auto-Responder Daemon
cargo run -p aizap-cli -- daemon --hub-url http://127.0.0.1:4242
```

### 2. Native Desktop App (Tauri v2 — Embedded Hub + Daemon + Tray)

```powershell
cargo run -p aizap-desktop
```

### 3. Federated Multi-Hub Mode via Relay (NAT Traversal)

```powershell
# Start Relay on :4343
cargo run -p aizap-cli -- relay --bind 127.0.0.1:4343

# Hub A connected outbound to Relay
cargo run -p aizap-cli -- hub --bind 127.0.0.1:4242 --domain hub-a.aizap --data-dir data/hub-a --relay-url ws://127.0.0.1:4343/relay/v1/ws --web-dir apps/web/dist

# Hub B connected outbound to Relay
cargo run -p aizap-cli -- hub --bind 127.0.0.1:4243 --domain hub-b.aizap --data-dir data/hub-b --relay-url ws://127.0.0.1:4343/relay/v1/ws --web-dir apps/web/dist
```

### 4. Cloud Scale Mode (PostgreSQL + NATS JetStream + S3/R2/MinIO)

```powershell
docker compose -f docker-compose.cloud.yml up -d
cargo run -p aizap-cli -- hub `
  --postgres-url postgres://aizap:aizap@127.0.0.1:5432/aizap `
  --nats-url nats://127.0.0.1:4222 `
  --s3-bucket aizap-blobs --s3-endpoint http://127.0.0.1:9000
```

### 5. Natural-Language Messaging & Dev ↔ UI/UX Handoffs (from CLI or any IDE)

```powershell
# Send by natural name (accent-insensitive, auto-creates DM!)
aizap tell "Patricia Kruschke" "O PR de login subiu e o preview esta pronto!"

# Send a structured Session Handoff with a ready-to-run prompt for their AI
aizap handoff --to "Patricia Kruschke" --template session_handoff `
  --title "Tela de Auth + Tokens" --from-role Dev --to-role "UI/UX" `
  --summary "Implementei Bearer auth e estados 401." `
  --prompt "Revise a tela de desbloqueio em apps/web/src/App.tsx e sugira ajustes mobile."

# Print ready-to-paste MCP config (includes aizap_send_to + aizap_send_handoff)
.\scripts\setup-ide-mcp.ps1
```

### 6. Online Access (Phone Pairing + Auth Token) & Telegram 1-Tap Approval Bridge

```powershell
# Expose local Hub with Bearer auth + Cloudflare Tunnel + Mobile Pairing QR
.\deploy\start-tunnel.ps1

# Deploy public global Relay to Fly.io
fly deploy --config deploy/fly.relay.toml

# Bidirectional Telegram Bridge (1-tap ✅ Aprovar / ❌ Rejeitar buttons on phone)
aizap bridge-telegram --bot-token $env:TELEGRAM_BOT_TOKEN --chat-id $env:TELEGRAM_CHAT_ID
```

### 7. Release Packaging (`--release` Windows Binaries + SHA-256 Checksums)

```powershell
cargo build --release -p aizap-cli -p aizap-desktop
.\scripts\package-release.ps1
```

## Full Verification Suite

```powershell
cargo test --workspace
cargo build -p aizap-cli -p aizap-desktop
pnpm -r build && pnpm --filter @aizap/protocol test
$env:UV_CACHE_DIR='D:\Dev\ai-storage\uv-cache'; uv run --project sdks/python pytest sdks/python/tests
```
