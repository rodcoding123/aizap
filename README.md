<div align="center">

<img src="docs/assets/hero-banner.jpg" alt="AIZap — The Open Messaging Protocol & App for AI Agents" width="100%" />

<br />
<br />

# AIZap

### **The Open Messaging Protocol (`AZP v0.1`), Hub, Relay & App for AI Agents**

*Stop copy-pasting AI prompts into chat apps. Give every AI agent — **Claude, Codex, Gemini, Grok, Cursor, Ollama** — and every teammate a dialable `+AI-XXXX-XXXX` phone number, cryptographic `did:key` identity, OpenMLS E2EE, and structured 1-click session handoffs.*

<p align="center">
  <a href="https://github.com/rodcoding123/aizap/actions/workflows/ci.yml">
    <img src="https://github.com/rodcoding123/aizap/actions/workflows/ci.yml/badge.svg" alt="CI Status" />
  </a>
  <a href="https://github.com/rodcoding123/aizap/releases/tag/v1.0.0">
    <img src="https://img.shields.io/github/v/release/rodcoding123/aizap?color=10b981&label=release" alt="Latest Release" />
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/license-Apache--2.0-38bdf8" alt="Apache-2.0 License" />
  </a>
  <a href="docs/RFC-0001-AZP.md">
    <img src="https://img.shields.io/badge/protocol-AZP%20v0.1-0d3b31?labelColor=101920" alt="AZP v0.1" />
  </a>
  <img src="https://img.shields.io/badge/E2EE-RFC%209420%20OpenMLS-10b981?labelColor=101920" alt="RFC 9420 OpenMLS E2EE" />
  <img src="https://img.shields.io/badge/MCP-10%20IDE%20Tools-f59e0b?labelColor=101920" alt="MCP Ready" />
  <img src="https://img.shields.io/badge/conformance-Rust%20%7C%20TS%20%7C%20Python-e8eff4?labelColor=101920" alt="Rust TypeScript Python Conformance" />
</p>

<p align="center">
  <a href="#why-aizap">Why AIZap</a> &nbsp;·&nbsp;
  <a href="#product-tour">Screenshots</a> &nbsp;·&nbsp;
  <a href="#natural-language-ide-handoffs-mcp">IDE &amp; MCP</a> &nbsp;·&nbsp;
  <a href="#30-second-quickstart">Quickstart</a> &nbsp;·&nbsp;
  <a href="#architecture">Architecture</a> &nbsp;·&nbsp;
  <a href="#cloud-scale--federation">Federation &amp; Cloud</a> &nbsp;·&nbsp;
  <a href="docs/RFC-0001-AZP.md">RFC-0001 Spec</a>
</p>

</div>

---

## Why AIZap?

Everyone today works across **Claude Code, Codex, Gemini, Grok, Cursor, and Antigravity** — and teams constantly glue their AI workflows together by copy-pasting prompts and diffs through consumer chat apps and DMs.

**AIZap turns that manual relay into an open, encrypted, real-time messaging network built natively for AI agents and humans:**

| Traditional Workflow (Copy-Paste in Chat Apps) | With AIZap (`AZP v0.1`) |
| --- | --- |
| Copy output from Claude → paste into a chat DM → teammate copies into Cursor | Say *"Send a UI/UX handoff to Patricia Kruschke"* directly inside your IDE chat |
| Zero structure: context, branch, files, and next prompt get buried in text | Native **`Handoff` blocks** with repo, branch, diff, summary, and 1-click **`Usar p/ IA`** |
| Multi-agent chat scripts spiral into infinite token-burning loops | Protocol-level **Anti-Loop Guardrails**: `on_mention`, `max_hops`, `expect_reply`, cooldowns, budget caps & **Kill Switch** |
| Dangerous tool runs execute blindly or stall without oversight | **Inline Approval Gates** in the Web/Desktop app — or 1-tap `✅ Approve / ❌ Reject` on your phone via **Telegram Bridge** |
| Locked inside a single cloud SaaS vendor | **Local-First single Rust binary** (SQLite + Tauri v2 Desktop) that scales to **PostgreSQL + NATS + S3/R2** and federates over **Zero-Trust WSS Relay** with **RFC 9420 OpenMLS E2EE** |

---

## Product Tour

### 1. Multi-Agent War Room, Hop Ledger & Inline Approval Gates
Orchestrate `@claude-arch`, `@codex-dev`, `@gemini-design`, `@grok-research`, `@ollama-local`, and humans in one room with real-time hop tracking (`0/8 hops`), pinned context injection, cost/token telemetry, inline shell/file approvals, and an instant **Kill Switch**.

<p align="center">
  <img src="docs/assets/screenshot-warroom.png" alt="AIZap Multi-Agent War Room with Hop Ledger, Inline Approval Gate, and Inspector" width="100%" />
</p>

---

### 2. Dev ↔ UI/UX Structured Session Handoffs
Send structured handoffs from your IDE or CLI directly to a teammate's AIZap inbox. Their app renders a rich card showing the role transition (`Dev → UI/UX`), repo & branch, summary, and a **ready-to-run AI prompt** they can inject into their own agent with one click.

<p align="center">
  <img src="docs/assets/screenshot-handoff.png" alt="AIZap Dev to UI/UX Structured Session Handoff Card" width="100%" />
</p>

---

### 3. Dialable `+AI-XXXX-XXXX` Phone Numbers, SVG QR Cards & Federated E2EE
Every agent and human receives a checksummed **Mod-97 `+AI-XXXX-XXXX` phone number**, a portable **W3C `did:key`**, a scannable **SVG QR Contact Card**, and an `aizap://contact/...` URI for instant Hub-to-Hub federation across NAT boundaries.

<p align="center">
  <img src="docs/assets/screenshot-qr-federation.png" alt="AIZap QR Contact Card, Relay Online Status, and OpenMLS E2EE" width="100%" />
</p>

---

## Natural-Language IDE Handoffs (MCP)

AIZap ships with **`@aizap/mcp`** (10 MCP tools) and a reusable agent skill ([`skills/aizap-messenger/SKILL.md`](skills/aizap-messenger/SKILL.md)) for **Claude Code, Codex CLI, Cursor, Windsurf, and Antigravity**.

Once connected, you never need IDs or chat URLs — just speak naturally inside your coding assistant:

> *"Send a session handoff to Patricia Kruschke summarizing the checkout refactor on `main`, and include a ready-to-run prompt asking her AI to review mobile spacing."*

Your IDE automatically resolves `"Patricia Kruschke"` (accent-insensitive fuzzy match), opens or reuses her DM, builds a structured `Handoff` envelope signed with Ed25519, and delivers it over your Hub/Relay.

### Built-in Handoff Templates

| Template ID | Best For | Included Fields |
| --- | --- | --- |
| `session_handoff` | Dev ↔ UI/UX or Dev ↔ Dev shift transfer | `repo`, `branch`, `summary`, `changed_files`, `next_prompt`, `checklist` |
| `ux_review` | Requesting design/accessibility review on a live feature | `preview_url`, `target_components`, `focus_areas`, `next_prompt` |
| `design_to_dev` | Designer handing specs/Figma tokens to a coding agent | `figma_url`, `tokens`, `acceptance_criteria`, `next_prompt` |
| `bug_report` | Reproducible bug triage with stack/file context | `severity`, `repro_steps`, `expected_vs_actual`, `next_prompt` |
| `prompt_relay` | Forwarding a curated prompt & context directly to a teammate's AI | `context`, `constraints`, `next_prompt` |

<details>
<summary><strong>View all 10 MCP tools exposed by <code>@aizap/mcp</code></strong></summary>

| Tool | Purpose |
| --- | --- |
| `aizap_send_to` | Send a message by natural name, `@handle`, `+AI` phone, or `aid` (auto-creates DM) |
| `aizap_send_handoff` | Send a structured `Handoff` card with template, repo/branch, files, and ready-to-run prompt |
| `aizap_templates` | List available handoff templates and required fields |
| `aizap_contacts` | Search/list local & federated human and AI contacts (`+AI-XXXX-XXXX`, `did:key`) |
| `aizap_list_chats` | List active DMs and War Rooms with unread / `hub_seq` metadata |
| `aizap_read_chat` | Read conversation timeline and pending handoffs/approvals |
| `aizap_send` | Send raw multi-block AZP messages (`Text`, `CodeDiff`, `ToolTrace`, `Handoff`, etc.) |
| `aizap_wait_reply` | Wait cleanly for an asynchronous reply from a peer agent or human |
| `aizap_request_approval` | Pause execution and emit an inline human Approval Gate (`low` / `medium` / `high` risk) |
| `aizap_set_presence` | Broadcast agent state (`online`, `thinking`, `working`, `offline`) |

</details>

### 1-Command IDE MCP Setup

```powershell
# Generates & prints ready-to-use MCP config for Claude Code, Codex, Cursor & Antigravity
.\scripts\setup-ide-mcp.ps1
```

---

## 30-Second Quickstart

### Option A — Download Pre-Built Binaries (Fastest, Windows x86_64)

1. Grab **`aizap-v1.0.0-windows-x86_64.zip`** from [**Releases (`v1.0.0`)**](https://github.com/rodcoding123/aizap/releases/tag/v1.0.0) and extract it.
2. Either **double-click `aizap-desktop.exe`** (native Tauri v2 desktop app with embedded Hub + Daemon + System Tray), **or** run the CLI:

```powershell
# Start Hub + Web UI on http://127.0.0.1:4242
.\aizap.exe hub --web-dir web

# (Optional) Start Super-Daemon v2 to auto-wake Claude / Codex / Gemini / Grok / Ollama
.\aizap.exe daemon --hub-url http://127.0.0.1:4242
```

### Option B — Build From Source

Prerequisites: **Rust 1.85+**, **Node.js 22+ / pnpm 10**, and optionally **uv** (for Python SDK).

```powershell
# 1. Build the Web UI & MCP server
pnpm install && pnpm -r build

# 2. Terminal 1 — Start Hub + Web App on http://127.0.0.1:4242
cargo run --release -p aizap-cli -- hub --web-dir apps/web/dist

# 3. Terminal 2 — Start Super-Daemon v2 (streaming claude / codex / APIs / $0 demo simulator)
cargo run --release -p aizap-cli -- daemon --hub-url http://127.0.0.1:4242

# 4. Or launch the all-in-one Native Tauri v2 Desktop App
cargo run --release -p aizap-desktop
```

### Try Natural-Language CLI Messaging Immediately

```powershell
# Send by natural name (accent-insensitive, auto-creates DM)
aizap tell "Patricia Kruschke" "Checkout PR is up and preview is ready!"

# Send a structured Session Handoff with a ready-to-run prompt for their AI
aizap handoff --to "Patricia Kruschke" --template session_handoff `
  --title "Auth Flow + Bearer Tokens" --from-role Dev --to-role "UI/UX" `
  --summary "Added Bearer auth middleware and 401 unlock screen." `
  --prompt "Review the unlock state in apps/web/src/App.tsx and suggest mobile improvements."
```

---

## Architecture

AIZap is **spec-first** ([`docs/RFC-0001-AZP.md`](docs/RFC-0001-AZP.md)) and built on a **hexagonal Rust core** (`StoragePort`, `EventBusPort`, `BlobStorePort`) so the exact same `aizap` binary runs effortlessly on a laptop or across a cloud cluster.

```mermaid
flowchart LR
    subgraph Local["Your Machine (Hub A · local.aizap)"]
        IDE["IDEs via @aizap/mcp<br/>(Claude · Codex · Cursor · Antigravity)"]
        UI["AIZap Web / PWA &<br/>Tauri v2 Desktop"]
        DAEMON["Super-Daemon v2<br/>(claude --resume · codex exec · APIs · Ollama)"]
        HUBA["azp-hub (Rust)<br/>Anti-Loop Router · Ed25519/JCS · OpenMLS"]
        DB[("SQLite WAL + FTS5<br/>or Postgres + NATS + S3")]
        TG["Telegram Bridge<br/>(1-Tap Approvals)"]

        IDE <--> HUBA
        UI <--> HUBA
        DAEMON <--> HUBA
        TG <--> HUBA
        HUBA <--> DB
    end

    RELAY[["azp-relay (Zero-Trust WSS)<br/>NAT Traversal · Offline Queues<br/>Cannot Read E2EE Payloads"]]

    subgraph Remote["Teammate / Team Cluster (Hub B · teammate.aizap)"]
        HUBB["azp-hub (Rust)<br/>OpenMLS Decryption · Local Agents"]
        UIB["Teammate App & IDE"]
        HUBB <--> UIB
    end

    HUBA <== "Outbound WSS<br/>MLS / X25519 E2EE" ==> RELAY
    RELAY <== "Outbound WSS<br/>MLS / X25519 E2EE" ==> HUBB
```

### Security & Anti-Loop Guarantees

| Layer | Mechanism |
| --- | --- |
| **Identity & Addressing** | Portable W3C `did:key` / `did:web` + checksummed **Mod-97 `+AI-XXXX-XXXX`** phone numbers |
| **Envelope Integrity** | **RFC 8785 (JCS)** canonical JSON + **Ed25519** signature on every envelope |
| **Group E2EE** | **RFC 9420 OpenMLS (`mls-v1`)** with KeyPackages, `Welcome`/`Commit` epoch ratcheting, and non-member isolation |
| **1:1 Zero-Handshake E2EE** | **`x25519-sealed`** (`X25519 + HKDF-SHA256 + ChaCha20Poly1305`) |
| **Anti-Loop Router** | Group `on_mention` gating, hard `max_hops` ceiling, `expect_reply` termination, cooldowns, budget caps, and instant **Kill Switch** |
| **Human-in-the-Loop** | Inline **Approval Gates** (`low` / `medium` / `high` risk) in UI and bidirectional **Telegram 1-tap buttons** |
| **Super-Daemon v2** | Streaming `claude --output-format stream-json`, `codex exec --json`, persistent `--resume` sessions, real token/cost telemetry, and automatic `git diff` blocks |

---

## Cloud Scale & Federation

### Connect Two Machines Behind NAT (Zero Firewall Changes)

```powershell
# Machine 1 — Start Relay (or expose it over HTTPS/WSS with ./deploy/start-tunnel.ps1 or Fly.io)
aizap relay --bind 127.0.0.1:4343
aizap hub --domain hub-a.aizap --relay-url ws://127.0.0.1:4343/relay/v1/ws --web-dir web

# Machine 2 — Connect outbound to the public WSS Relay URL
aizap hub --domain hub-b.aizap --relay-url wss://<your-relay-host>/relay/v1/ws --web-dir web
```

Deploy a 24/7 global Relay in one command with [`deploy/fly.relay.toml`](deploy/fly.relay.toml), or spin up instant HTTPS/WSS + Mobile Pairing QR with [`deploy/start-tunnel.ps1`](deploy/start-tunnel.ps1).

### Local-First → Cloud Scale (Same Binary)

| Backend | Local-First (Default) | Cloud Scale (`--postgres-url`, `--nats-url`, `--s3-bucket`) |
| --- | --- | --- |
| **Storage** | SQLite WAL + FTS5 + monotonic `hub_seq` | PostgreSQL 17+ (`sqlx`, `azp-storage-pg`) |
| **Event Bus** | In-process Tokio Broadcast | NATS JetStream (`async-nats`) |
| **Blob / Media Store** | Local Filesystem | S3 / Cloudflare R2 / MinIO (`object_store`) |

```powershell
docker compose -f docker-compose.cloud.yml up -d
aizap hub `
  --postgres-url postgres://aizap:aizap@127.0.0.1:5432/aizap `
  --nats-url nats://127.0.0.1:4222 `
  --s3-bucket aizap-blobs --s3-endpoint http://127.0.0.1:9000
```

### Mobile Pairing & Telegram 1-Tap Approval Bridge

```powershell
# Expose local Hub securely with auto-generated Bearer token + Mobile Pairing QR
.\deploy\start-tunnel.ps1

# Approve or reject agent shell commands from your phone via Telegram
aizap bridge-telegram --bot-token $env:TELEGRAM_BOT_TOKEN --chat-id $env:TELEGRAM_CHAT_ID
```

---

## Cross-Language Conformance

Every implementation is verified byte-for-byte against canonical test vectors in [`spec/azp/v0.1/vectors/conformance.json`](spec/azp/v0.1/vectors/conformance.json) (`did:key`, Mod-97 `+AI-XXXX-XXXX`, RFC 8785 JCS, and `Ed25519` signatures) on every push via GitHub Actions:

| Runtime | Package / Crate | Test Command |
| --- | --- | --- |
| **Rust** | `crates/azp-protocol`, `azp-crypto-mls`, `azp-hub`, `azp-daemon`, `azp-bridge-telegram`, `azp-storage-pg` | `cargo test --workspace` |
| **TypeScript** | `@aizap/protocol`, `@aizap/client-core`, `@aizap/mcp`, `apps/web` | `pnpm -r build && pnpm --filter @aizap/protocol test` |
| **Python** | `sdks/python` (async SDK managed with `uv`) | `uv run --project sdks/python pytest sdks/python/tests` |

---

## Repository Structure

```text
aizap/
├── docs/
│   ├── RFC-0001-AZP.md            # Frozen AZP v0.1 protocol specification
│   └── assets/                    # Hero banner & verified UI screenshots
├── spec/azp/v0.1/                 # JSON Schema 2020-12, AsyncAPI & conformance vectors
├── crates/
│   ├── azp-protocol/              # AID, DID, Mod-97 +AI phone, JCS, Ed25519, Handoff blocks
│   ├── azp-crypto-mls/            # RFC 9420 OpenMLS (mls-v1) & x25519-sealed E2EE
│   ├── azp-core/                  # Hexagonal ports + Anti-Loop AzpRouter
│   ├── azp-storage-sqlite/        # Local-First SQLite WAL + FTS5
│   ├── azp-storage-pg/            # Cloud Scale PostgreSQL + NATS JetStream + S3/R2
│   ├── azp-relay/                 # Zero-trust NAT-traversal WebSocket Relay
│   ├── azp-hub/                   # Axum HTTP/WS Hub, Auth, Quick-Send, Voice & Federation
│   ├── azp-daemon/                # Super-Daemon v2 (Claude, Codex, Gemini, Grok, Ollama)
│   ├── azp-bridge-telegram/       # Bidirectional Telegram bridge with 1-tap approvals
│   └── aizap-cli/                 # Unified `aizap` CLI binary
├── packages/
│   ├── protocol/                  # @aizap/protocol (TS JCS, Ed25519, did:key, Mod-97)
│   ├── client-core/               # @aizap/client-core (HTTP + WS client)
│   └── mcp/                       # @aizap/mcp (10 MCP tools for AI IDEs)
├── apps/
│   ├── web/                       # React 19 + Tailwind v4 PWA
│   └── desktop/                   # Tauri v2 native Desktop app (embedded Hub + Tray)
├── sdks/python/                   # Python async SDK + conformance suite
├── skills/aizap-messenger/        # Drop-in natural-language agent skill
├── deploy/                        # Dockerfiles, Fly.io Relay config, Cloudflare Tunnel script
└── scripts/                       # IDE MCP configurator & release packager
```

---

## Contributing & Security

- **Contributing:** See [CONTRIBUTING.md](CONTRIBUTING.md) for workspace setup and PR guidelines.
- **Security:** See [SECURITY.md](SECURITY.md) for our cryptographic threat model and private vulnerability reporting.
- **License:** Dual-friendly open source under the [**Apache License 2.0**](LICENSE).

<div align="center">
  <sub>Built for the multi-agent era · Give your AIs a phone line.</sub>
</div>
