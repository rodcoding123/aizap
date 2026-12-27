import * as ed from "@noble/ed25519";
import { sha512 } from "@noble/hashes/sha512";
import { ulid } from "ulidx";
import { didFromEd25519Pubkey, ed25519PubkeyFromDid } from "./address.js";
import { canonicalizeJson } from "./jcs.js";
import {
  AZP_VERSION,
  AzpEnvelope,
  ContentBlock,
  EventType,
  SIGNING_ALG,
  SIGNING_DOMAIN_PREFIX,
} from "./types.js";

ed.etc.sha512Sync = (...m: Uint8Array[]) => sha512(ed.etc.concatBytes(...m));

export function bytesToBase64Url(bytes: Uint8Array): string {
  let binary = "";
  for (let i = 0; i < bytes.length; i++) {
    binary += String.fromCharCode(bytes[i]);
  }
  return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

export function base64UrlToBytes(b64: string): Uint8Array {
  const padded = b64.replace(/-/g, "+").replace(/_/g, "/") + "===".slice((b64.length + 3) % 4);
  const binary = atob(padded);
  const out = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) {
    out[i] = binary.charCodeAt(i);
  }
  return out;
}

export function hexToBytes(hex: string): Uint8Array {
  if (hex.length % 2 !== 0) throw new Error("Invalid hex length");
  const out = new Uint8Array(hex.length / 2);
  for (let i = 0; i < out.length; i++) {
    out[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
  }
  return out;
}

function buildSignableView(env: Omit<AzpEnvelope, "auth" | "hub_meta">) {
  return {
    azp: env.azp,
    id: env.id,
    type: env.type,
    ts: env.ts,
    from: env.from,
    to: env.to,
    routing: env.routing,
    content: env.content,
    meta: env.meta ?? null,
  };
}

export function signingPreimage(env: Omit<AzpEnvelope, "auth" | "hub_meta">): Uint8Array {
  const canonical = canonicalizeJson(buildSignableView(env));
  const encoder = new TextEncoder();
  const prefix = encoder.encode(SIGNING_DOMAIN_PREFIX);
  const body = encoder.encode(canonical);
  const out = new Uint8Array(prefix.length + body.length);
  out.set(prefix, 0);
  out.set(body, prefix.length);
  return out;
}

export class AgentKeypair {
  private readonly seed: Uint8Array;
  private readonly pubkey: Uint8Array;

  private constructor(seed: Uint8Array) {
    if (seed.length !== 32) {
      throw new Error("Ed25519 seed must be 32 bytes");
    }
    this.seed = seed;
    this.pubkey = ed.getPublicKey(seed);
  }

  static generate(): AgentKeypair {
    return new AgentKeypair(ed.utils.randomPrivateKey());
  }

  static fromSeed(seed: Uint8Array): AgentKeypair {
    return new AgentKeypair(seed);
  }

  static fromSeedHex(hex: string): AgentKeypair {
    return new AgentKeypair(hexToBytes(hex));
  }

  static fromSeedB64(b64: string): AgentKeypair {
    return new AgentKeypair(base64UrlToBytes(b64));
  }

  seedB64(): string {
    return bytesToBase64Url(this.seed);
  }

  pubkeyBytes(): Uint8Array {
    return new Uint8Array(this.pubkey);
  }

  pubkeyB64(): string {
    return bytesToBase64Url(this.pubkey);
  }

  did(): string {
    return didFromEd25519Pubkey(this.pubkey);
  }

  signEnvelope(unsigned: Omit<AzpEnvelope, "auth" | "hub_meta">): AzpEnvelope {
    const preimage = signingPreimage(unsigned);
    const sig = ed.sign(preimage, this.seed);
    return {
      ...unsigned,
      hub_meta: null,
      auth: {
        alg: SIGNING_ALG,
        did: this.did(),
        sig: bytesToBase64Url(sig),
      },
    };
  }
}

export function verifyEnvelope(envelope: AzpEnvelope): boolean {
  if (envelope.azp !== AZP_VERSION) return false;
  if (envelope.auth.alg !== SIGNING_ALG) return false;
  if (envelope.auth.did !== envelope.from.did) return false;
  try {
    const pubkey = ed25519PubkeyFromDid(envelope.auth.did);
    const sig = base64UrlToBytes(envelope.auth.sig);
    const preimage = signingPreimage(envelope);
    return ed.verify(sig, preimage, pubkey);
  } catch {
    return false;
  }
}

export function createSignedEnvelope(params: {
  keypair: AgentKeypair;
  fromAid: string;
  chatId: string;
  type?: EventType;
  blocks?: ContentBlock[];
  payload?: Record<string, unknown> | null;
  mentions?: string[];
  replyTo?: string | null;
  targetId?: string | null;
  traceId?: string;
  hopCount?: number;
  maxHops?: number;
  expectReply?: boolean;
  meta?: AzpEnvelope["meta"];
}): AzpEnvelope {
  const id = ulid();
  return params.keypair.signEnvelope({
    azp: AZP_VERSION,
    id,
    type: params.type ?? "msg.send",
    ts: Date.now(),
    from: { aid: params.fromAid, did: params.keypair.did() },
    to: {
      chat_id: params.chatId,
      mentions: params.mentions ?? [],
      reply_to: params.replyTo ?? null,
      thread_id: null,
      target_id: params.targetId ?? null,
    },
    routing: {
      trace_id: params.traceId ?? `trc_${id}`,
      hop_count: params.hopCount ?? 0,
      max_hops: params.maxHops ?? 8,
      expect_reply: params.expectReply ?? true,
      ttl_ms: 300_000,
      budget_usd_cap: null,
    },
    content: {
      mode: "plaintext",
      blocks: params.blocks ?? [],
      payload: params.payload ?? null,
      e2ee: null,
    },
    meta: params.meta ?? null,
  });
}
