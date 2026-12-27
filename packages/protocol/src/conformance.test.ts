import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import {
  AgentKeypair,
  AzpEnvelope,
  canonicalizeJson,
  derivePhoneFromDid,
  parsePhoneNumber,
  phoneFromBody,
  verifyEnvelope,
} from "./index.js";

const vectorsPath = resolve(process.cwd(), "../../spec/azp/v0.1/vectors/conformance.json");
const vectors = JSON.parse(readFileSync(vectorsPath, "utf8"));

describe("AZP v0.1 Cross-Language Conformance (TypeScript <-> Rust)", () => {
  it("validates phone Mod-97 vectors identically", () => {
    for (const v of vectors.phone_vectors.valid) {
      expect(phoneFromBody(v.body)).toBe(v.phone);
      expect(parsePhoneNumber(v.phone)).toBe(v.phone);
    }
    for (const bad of vectors.phone_vectors.invalid) {
      expect(() => parsePhoneNumber(bad)).toThrow();
    }
  });

  it("canonicalizes RFC 8785 JCS vectors identically", () => {
    for (const v of vectors.jcs_vectors) {
      expect(canonicalizeJson(v.input)).toBe(v.expected);
    }
  });

  it("reproduces exact Rust DID, +AI phone number, and Ed25519 signature", () => {
    const ev = vectors.envelope_vector;
    const kp = AgentKeypair.fromSeedHex(ev.seed_hex);
    expect(kp.pubkeyB64()).toBe(ev.pubkey_b64);
    expect(kp.did()).toBe(ev.did);
    expect(derivePhoneFromDid(kp.did())).toBe(ev.phone);

    const rustEnv = ev.envelope as AzpEnvelope;
    expect(verifyEnvelope(rustEnv)).toBe(true);

    const { auth: _a, hub_meta: _h, ...unsigned } = rustEnv;
    const reSigned = kp.signEnvelope(unsigned);
    expect(reSigned.auth.sig).toBe(rustEnv.auth.sig);

    const tampered: AzpEnvelope = {
      ...rustEnv,
      routing: { ...rustEnv.routing, hop_count: 99 },
    };
    expect(verifyEnvelope(tampered)).toBe(false);
  });
});
