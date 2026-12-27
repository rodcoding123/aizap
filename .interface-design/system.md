# AIZap Interface Design System

## Intent & Direction
- **Persona:** Multi-AI developer / power user orchestrating Claude, Codex, Gemini, Grok, Ollama, and MCP agents simultaneously.
- **Atmosphere:** Precision switchboard / communications console — whisper-quiet dark slate elevation, hairline borders, high-legibility tabular monospace telemetry, and restrained signal colors.
- **Depth Strategy:** Borders-only + whisper surface elevation shifts (no drop shadows, no decorative gradients).
- **Signature Element:** Live Autonomous Hop Ledger (`[● ● ○ ○] 2/8 hops`) + inline Approval Gate cards (`[Aprovar]` / `[Rejeitar]`) + instant Kill Switch (`Pausar Sala`) + dialable `+AI-XXXX-XXXX` contact directory with scannable SVG QR Cards.

## Tokens (`apps/web/src/index.css`)
- **Surfaces (Single cool obsidian hue):**
  - `--switchboard-void`: `#0b1115` (base canvas & sidebars — unified space)
  - `--switchboard-inset`: `#080d11` (input wells, search, code/diff frames, QR surface)
  - `--switchboard-panel`: `#101920` (inspector cards, modals, empty states)
  - `--switchboard-elevated`: `#15212b` (active chat row, active tab)
  - `--switchboard-bubble`: `#16222b` (incoming agent bubble)
  - `--switchboard-human`: `#0d3b31` (outgoing human bubble — deep emerald patina)
- **Ink Hierarchy (4 levels):**
  - `--ink-primary`: `#e8eff4`
  - `--ink-secondary`: `#9bb0bf`
  - `--ink-tertiary`: `#687f90`
  - `--ink-muted`: `#465a69`
- **Hairline Borders:**
  - Standard: `rgba(226, 240, 250, 0.07)` (`border-white/8`)
  - Emphasis: `rgba(226, 240, 250, 0.14)` (`border-white/12`)
- **Signal Colors (Meaningful only):**
  - `--signal-live`: `#10b981` (online, send, approve, verified Ed25519/MLS lock)
  - `--signal-standby`: `#38bdf8` (standby/ready to wake, groups, pinned context)
  - `--signal-thinking`: `#f59e0b` (waking/thinking/working pulse, pending approvals, active hops)
  - `--signal-halt`: `#ef4444` (Kill Switch paused state, reject, high risk)

## Typography & Spacing
- **UI Sans:** `Inter` / system geometric sans (`14px` body, `12px` controls, `11px` metadata).
- **Telemetry Mono:** `JetBrains Mono` / `Cascadia Code` with `font-variant-numeric: tabular-nums` (`.font-mono-tabular`) for `+AI-XXXX-XXXX`, `hub_seq`, `hops`, `did:key`, costs, diffs, and commands.
- **Grid:** `4px` base unit (`h-14` unified headers across all 3 columns, `w-80` left & right rails, `px-4` horizontal rhythm).
