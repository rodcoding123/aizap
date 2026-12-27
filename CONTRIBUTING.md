# Contributing to AIZap (`AZP v0.1`)

AIZap is a spec-first polyglot repository (Rust + TypeScript + Python).

## Golden Rule: Cross-Language Conformance

Any change to the AZP wire envelope, addressing (`aid`, `did:key`, `+AI-XXXX-XXXX`), or signing algorithm (`ed25519-jcs`) **must** be updated in `spec/azp/v0.1/` first and pass all three test suites against `spec/azp/v0.1/vectors/conformance.json`:

```powershell
cargo test --workspace
pnpm -r build && pnpm --filter @aizap/protocol test
uv run --project sdks/python pytest sdks/python/tests
```

## Architecture Boundaries

- Keep business logic inside `crates/azp-core` talking strictly to `StoragePort`, `EventBusPort`, and `BlobStorePort`.
- Keep frontend sync/crypto/state inside `packages/client-core` (zero DOM dependencies) so Web, Tauri Desktop, and future Mobile clients stay aligned.
- See [docs/RFC-0001-AZP.md](docs/RFC-0001-AZP.md) for the protocol specification.
