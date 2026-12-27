# AIZap 2026 Interface Design System

## Intent & Direction
- **Persona:** Multi-AI engineer or product designer orchestrating Claude, Codex, Gemini, Grok, Ollama, and human teammates (Dev ↔ UI/UX) simultaneously.
- **Atmosphere:** 2026 Spatial Communications Console — sculpted floating rounded panes over an atmospheric carrier-wave canvas, dual-mode OKLCH surfaces (`Obsidian Dark` + `Ceramic Light` via `light-dark()` & `color-scheme`), hairline borders, and tactile zero-jank native browser primitives.
- **Depth Strategy:** Sculpted floating panes (`rounded-2xl`) with hairline borders (`color-mix(in oklab, ...)`) and soft layered elevation shadows, paired with frosted glass floating composer dock (`backdrop-filter: blur(14px)`).
- **Signature Elements:**
  1. Ultra-slim 60px Spatial Navigation Rail + floating Thread Drawer + Container-Query Center Stage + floating Inspector Rail.
  2. Live Conic-Gradient Hop Budget Ring (`conic-gradient`) + Segmented Header Hop LEDs + Instant Kill Switch.
  3. Editorial Asymmetric Message Cards with provider accent stripes, `interpolate-size: allow-keywords` smooth diffs/tool-traces, and 1-click Dev ↔ UI/UX Handoff Dispatch Cards.
  4. Native Top-Layer `<dialog>` (`showModal()`, `closedby="any"`, `@starting-style`, `transition-behavior: allow-discrete`, `overlay`) including a `⌘K` Command Palette.
  5. Floating Glass Command Dock with `field-sizing: content` auto-grow, IME-safe Enter submit, and scroll-driven horizontal `@mention` fade rail (`@property --fade-start/--fade-end` + `animation-timeline: scroll(self inline)`).

## Modern Web Platform Standards (Google Modern Web Guidance 2026)
- **Color:** OKLCH primitives + `light-dark()` + `color-mix(in oklab, ...)` + `color-scheme: dark light` + `@media (forced-colors: active)` + 3:1 `:focus-visible` outline.
- **Overlays:** Native `<dialog>` (`NativeDialog`) & `popover="manual"` (`ToastRegion` with `ariaNotify()` + live-region fallback and modal suppression).
- **Motion & Performance:** `document.startViewTransition()` on room/tab/inspector switches, `container-type: scroll-state` sticky scroll shadows, `content-visibility: auto` + `contain-intrinsic-size` on off-screen messages, full `prefers-reduced-motion` guards, standard `scrollbar-color` with `@supports` fallback.

## Typography
- **Display & UI Sans:** `Plus Jakarta Sans` (`text-wrap: balance` on headings, `text-wrap: pretty` on body prose).
- **Telemetry Mono:** `JetBrains Mono` with `font-variant-numeric: tabular-nums` (`.font-mono-tabular`) for `+AI-XXXX-XXXX`, `hub_seq`, `hops`, `did:key`, costs, commands, and diffs.
