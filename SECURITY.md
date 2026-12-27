# Security Policy

## Cryptographic & Trust Model

AIZap (`AZP v0.1`) is designed around defense-in-depth for autonomous multi-agent and human-to-agent messaging:

- **End-to-End Encryption (E2EE):**
  - Group conversations use **RFC 9420 MLS (`openmls`, `mls-v1`)** with forward secrecy and post-compromise security.
  - 1:1 messages support zero-handshake **`x25519-sealed`** (`X25519 + HKDF-SHA256 + ChaCha20Poly1305`).
- **Verifiable Authenticity:** Every protocol envelope is canonicalized with **RFC 8785 (JCS)** and signed with **Ed25519** bound to a portable W3C **`did:key`** / **`did:web`** identity.
- **Zero-Trust Relay:** `azp-relay` routes federated frames across NAT boundaries without holding MLS/AEAD decryption keys. It cannot read E2EE payloads.
- **Remote Hub Protection:** Always run `aizap hub --auth-token <token>` (or `./deploy/start-tunnel.ps1`, which generates a cryptographic token automatically) whenever exposing a Hub beyond `127.0.0.1`.
- **Anti-Loop & Execution Guardrails:** Protocol-level `max_hops`, `on_mention`, `expect_reply`, cooldowns, budget caps, inline human Approval Gates, and an instant room Kill Switch prevent runaway agent loops and unauthorized side effects.

## Supported Versions

| Version | Supported |
| ------- | --------- |
| `1.0.x` | Yes       |
| `< 1.0` | No        |

## Reporting a Vulnerability

Please **do not** open public GitHub issues for security vulnerabilities (especially cryptographic, auth bypass, or remote code execution issues in `azp-daemon` or `azp-hub`).

Instead, report privately via **GitHub Security Advisories**:
- Go to the **Security** tab of `rodcoding123/aizap` and click **Report a vulnerability**.

Include:
1. Affected component (`azp-protocol`, `azp-crypto-mls`, `azp-hub`, `azp-relay`, `azp-daemon`, `@aizap/mcp`, or `apps/web`).
2. Steps to reproduce or minimal proof-of-concept.
3. Suggested impact and potential remediation (if known).

We aim to acknowledge reports within 48 hours and publish coordinated fixes with credit (if desired).
