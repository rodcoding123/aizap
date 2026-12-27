from __future__ import annotations

import hashlib
import re

BASE58_ALPHABET = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"
BASE58_INDEX = {c: i for i, c in enumerate(BASE58_ALPHABET)}
ED25519_MULTICODEC_PREFIX = bytes([0xED, 0x01])


def encode_base58btc(data: bytes) -> str:
    leading_zeros = 0
    for b in data:
        if b == 0:
            leading_zeros += 1
        else:
            break
    num = int.from_bytes(data, "big")
    chars: list[str] = []
    while num > 0:
        num, rem = divmod(num, 58)
        chars.append(BASE58_ALPHABET[rem])
    return ("1" * leading_zeros) + "".join(reversed(chars))


def decode_base58btc(s: str) -> bytes:
    if not s:
        return b""
    leading_zeros = 0
    for ch in s:
        if ch == "1":
            leading_zeros += 1
        else:
            break
    num = 0
    for ch in s:
        if ch not in BASE58_INDEX:
            raise ValueError(f"Invalid Base58BTC char: {ch!r}")
        num = num * 58 + BASE58_INDEX[ch]
    raw = num.to_bytes((num.bit_length() + 7) // 8, "big") if num > 0 else b""
    return (b"\x00" * leading_zeros) + raw


def parse_aid(raw: str) -> tuple[str, str, str]:
    cleaned = raw.strip()
    if cleaned.lower().startswith("azp://"):
        cleaned = cleaned[6:]
    cleaned = cleaned.lower()
    if cleaned.count("@") != 1:
        raise ValueError(f"Invalid AID: {raw!r}")
    handle, domain = cleaned.split("@", 1)
    if not re.match(r"^[a-z0-9][a-z0-9._-]{0,62}$", handle) or not re.match(
        r"^[a-z0-9][a-z0-9.-]{0,252}$", domain
    ):
        raise ValueError(f"Invalid AID: {raw!r}")
    return f"{handle}@{domain}", handle, domain


def did_from_ed25519_pubkey(pubkey: bytes) -> str:
    if len(pubkey) != 32:
        raise ValueError("Ed25519 public key must be 32 bytes")
    return "did:key:z" + encode_base58btc(ED25519_MULTICODEC_PREFIX + pubkey)


def ed25519_pubkey_from_did(did: str) -> bytes:
    if not did.startswith("did:key:z"):
        raise ValueError(f"Invalid or unsupported did:key: {did!r}")
    decoded = decode_base58btc(did[len("did:key:z") :])
    if len(decoded) != 34 or decoded[:2] != ED25519_MULTICODEC_PREFIX:
        raise ValueError(f"Invalid Ed25519 multicodec in {did!r}")
    return decoded[2:]


def phone_from_body(body: int) -> str:
    if not isinstance(body, int) or body < 0 or body > 999_999:
        raise ValueError(f"Invalid 6-digit phone body: {body}")
    check = 97 - ((body * 100) % 97)
    full = body * 100 + check
    return f"+AI-{full // 10_000:04d}-{full % 10_000:04d}"


def derive_phone_from_did(did: str) -> str:
    digest = hashlib.sha256(did.encode("utf-8")).digest()
    raw = int.from_bytes(digest[:4], "big")
    body = (raw % 900_000) + 100_000
    return phone_from_body(body)


def parse_phone_number(raw: str) -> str:
    s = raw.strip()
    if not re.match(r"^\+AI-[0-9]{4}-[0-9]{4}$", s):
        raise ValueError(f"Invalid AIZap phone number: {raw!r}")
    full = int(s[4:8] + s[9:13])
    check = full % 100
    if check < 1 or check > 97 or full % 97 != 0:
        raise ValueError(f"Invalid Mod-97 checksum: {raw!r}")
    return s


def extract_mention_handles(text: str) -> list[str]:
    found: list[str] = []
    for m in re.finditer(r"(^|[^a-zA-Z0-9_.-])@([a-zA-Z0-9][a-zA-Z0-9._@-]*)", text):
        raw = m.group(2).rstrip(".").lower()
        if raw and raw not in found:
            found.append(raw)
    return found
