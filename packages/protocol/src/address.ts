import { sha256 } from "@noble/hashes/sha2";

const BASE58_ALPHABET = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";
const BASE58_MAP = new Map<string, number>(
  Array.from(BASE58_ALPHABET).map((ch, idx) => [ch, idx]),
);
const ED25519_MULTICODEC_PREFIX = new Uint8Array([0xed, 0x01]);

export function encodeBase58Btc(bytes: Uint8Array): string {
  let leadingZeros = 0;
  while (leadingZeros < bytes.length && bytes[leadingZeros] === 0) {
    leadingZeros++;
  }
  const digits: number[] = [0];
  for (let i = 0; i < bytes.length; i++) {
    let carry = bytes[i];
    for (let j = 0; j < digits.length; j++) {
      const val = digits[j] * 256 + carry;
      digits[j] = val % 58;
      carry = Math.floor(val / 58);
    }
    while (carry > 0) {
      digits.push(carry % 58);
      carry = Math.floor(carry / 58);
    }
  }
  let out = "1".repeat(leadingZeros);
  for (let i = digits.length - 1; i >= 0; i--) {
    if (out.length === leadingZeros && digits[i] === 0 && i > 0) continue;
    out += BASE58_ALPHABET[digits[i]];
  }
  return out || "1";
}

export function decodeBase58Btc(input: string): Uint8Array {
  if (!input) return new Uint8Array(0);
  let leadingZeros = 0;
  while (leadingZeros < input.length && input[leadingZeros] === "1") {
    leadingZeros++;
  }
  const bytes: number[] = [0];
  for (let i = 0; i < input.length; i++) {
    const val = BASE58_MAP.get(input[i]);
    if (val === undefined) {
      throw new Error(`Invalid Base58BTC character '${input[i]}'`);
    }
    let carry = val;
    for (let j = 0; j < bytes.length; j++) {
      const x = bytes[j] * 58 + carry;
      bytes[j] = x & 0xff;
      carry = x >> 8;
    }
    while (carry > 0) {
      bytes.push(carry & 0xff);
      carry >>= 8;
    }
  }
  while (bytes.length > 0 && bytes[bytes.length - 1] === 0) {
    bytes.pop();
  }
  const out = new Uint8Array(leadingZeros + bytes.length);
  for (let i = 0; i < bytes.length; i++) {
    out[leadingZeros + i] = bytes[bytes.length - 1 - i];
  }
  return out;
}

export function parseAid(input: string): { aid: string; handle: string; domain: string } {
  const cleaned = input.trim().replace(/^azp:\/\//i, "").toLowerCase();
  const at = cleaned.indexOf("@");
  if (at <= 0 || at !== cleaned.lastIndexOf("@")) {
    throw new Error(`Invalid AID '${input}'`);
  }
  const handle = cleaned.slice(0, at);
  const domain = cleaned.slice(at + 1);
  if (!/^[a-z0-9][a-z0-9._-]{0,62}$/.test(handle) || !/^[a-z0-9][a-z0-9.-]{0,252}$/.test(domain)) {
    throw new Error(`Invalid AID '${input}'`);
  }
  return { aid: `${handle}@${domain}`, handle, domain };
}

export function didFromEd25519Pubkey(pubkey: Uint8Array): string {
  if (pubkey.length !== 32) {
    throw new Error("Ed25519 public key must be 32 bytes");
  }
  const buf = new Uint8Array(34);
  buf.set(ED25519_MULTICODEC_PREFIX, 0);
  buf.set(pubkey, 2);
  return `did:key:z${encodeBase58Btc(buf)}`;
}

export function ed25519PubkeyFromDid(did: string): Uint8Array {
  if (!did.startsWith("did:key:z")) {
    throw new Error(`Unsupported or invalid did:key '${did}'`);
  }
  const decoded = decodeBase58Btc(did.slice("did:key:z".length));
  if (decoded.length !== 34 || decoded[0] !== 0xed || decoded[1] !== 0x01) {
    throw new Error(`Invalid Ed25519 multicodec payload in '${did}'`);
  }
  return decoded.slice(2);
}

export function phoneFromBody(body: number): string {
  if (!Number.isInteger(body) || body < 0 || body > 999_999) {
    throw new Error(`Invalid 6-digit phone body: ${body}`);
  }
  const check = 97 - ((body * 100) % 97);
  const full = body * 100 + check;
  const hi = Math.floor(full / 10_000)
    .toString()
    .padStart(4, "0");
  const lo = (full % 10_000).toString().padStart(4, "0");
  return `+AI-${hi}-${lo}`;
}

export function derivePhoneFromDid(did: string): string {
  const digest = sha256(new TextEncoder().encode(did));
  const raw =
    ((digest[0] << 24) | (digest[1] << 16) | (digest[2] << 8) | digest[3]) >>> 0;
  const body = (raw % 900_000) + 100_000;
  return phoneFromBody(body);
}

export function parsePhoneNumber(input: string): string {
  const s = input.trim();
  if (!/^\+AI-[0-9]{4}-[0-9]{4}$/.test(s)) {
    throw new Error(`Invalid AIZap phone number '${input}'`);
  }
  const digits = s.slice(4, 8) + s.slice(9, 13);
  const full = Number(digits);
  const check = full % 100;
  if (check < 1 || check > 97 || full % 97 !== 0) {
    throw new Error(`Invalid Mod-97 checksum on phone number '${input}'`);
  }
  return s;
}

export function extractMentionHandles(text: string): string[] {
  const found: string[] = [];
  const regex = /(^|[^a-zA-Z0-9_.-])@([a-zA-Z0-9][a-zA-Z0-9._@-]*)/g;
  let match: RegExpExecArray | null;
  while ((match = regex.exec(text)) !== null) {
    const raw = match[2].replace(/\.+$/, "").toLowerCase();
    if (raw && !found.includes(raw)) {
      found.push(raw);
    }
  }
  return found;
}
