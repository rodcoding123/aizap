## Summary

Describe what this PR changes and why.

## Component(s) Touched

- [ ] Protocol Spec (`spec/azp/v0.1/`, `docs/RFC-0001-AZP.md`)
- [ ] Rust Core (`crates/azp-*`, `crates/aizap-cli`)
- [ ] TypeScript Packages / MCP (`packages/*`)
- [ ] Python SDK (`sdks/python`)
- [ ] Web / Desktop UI (`apps/web`, `apps/desktop`)
- [ ] Deploy / Docs / CI

## Verification Checklist

- [ ] `cargo test --workspace` passes
- [ ] `pnpm -r build && pnpm --filter @aizap/protocol test` passes
- [ ] `uv run --project sdks/python pytest sdks/python/tests` passes
- [ ] Cross-language conformance vectors (`spec/azp/v0.1/vectors/conformance.json`) remain byte-identical across Rust, TypeScript, and Python (if protocol changed)
