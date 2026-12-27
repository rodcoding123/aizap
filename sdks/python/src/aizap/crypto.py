from __future__ import annotations

import base64
from typing import Any

from cryptography.exceptions import InvalidSignature
from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey, Ed25519PublicKey

from .address import did_from_ed25519_pubkey, ed25519_pubkey_from_did
from .jcs import canonicalize_json

AZP_VERSION = "0.1"
SIGNING_ALG = "ed25519-jcs"
SIGNING_DOMAIN_PREFIX = b"azp:v0.1:envelope\n"


def b64url_encode(data: bytes) -> str:
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode("ascii")


def b64url_decode(data: str) -> bytes:
    pad = "=" * ((4 - len(data) % 4) % 4)
    return base64.urlsafe_b64decode(data + pad)


def signable_view(envelope: dict[str, Any]) -> dict[str, Any]:
    return {
        "azp": envelope["azp"],
        "id": envelope["id"],
        "type": envelope["type"],
        "ts": envelope["ts"],
        "from": envelope["from"],
        "to": envelope["to"],
        "routing": envelope["routing"],
        "content": envelope["content"],
        "meta": envelope.get("meta"),
    }


def signing_preimage(envelope: dict[str, Any]) -> bytes:
    canonical = canonicalize_json(signable_view(envelope))
    return SIGNING_DOMAIN_PREFIX + canonical.encode("utf-8")


class AgentKeypair:
    def __init__(self, private_key: Ed25519PrivateKey) -> None:
        self._priv = private_key
        self._pub = private_key.public_key()

    @classmethod
    def generate(cls) -> AgentKeypair:
        return cls(Ed25519PrivateKey.generate())

    @classmethod
    def from_seed(cls, seed: bytes) -> AgentKeypair:
        if len(seed) != 32:
            raise ValueError("Ed25519 seed must be 32 bytes")
        return cls(Ed25519PrivateKey.from_private_bytes(seed))

    @classmethod
    def from_seed_hex(cls, seed_hex: str) -> AgentKeypair:
        return cls.from_seed(bytes.fromhex(seed_hex))

    @classmethod
    def from_seed_b64(cls, seed_b64: str) -> AgentKeypair:
        return cls.from_seed(b64url_decode(seed_b64))

    def pubkey_bytes(self) -> bytes:
        return self._pub.public_bytes(
            encoding=serialization.Encoding.Raw,
            format=serialization.PublicFormat.Raw,
        )

    def pubkey_b64(self) -> str:
        return b64url_encode(self.pubkey_bytes())

    def did(self) -> str:
        return did_from_ed25519_pubkey(self.pubkey_bytes())

    def sign_envelope(self, unsigned: dict[str, Any]) -> dict[str, Any]:
        sig = self._priv.sign(signing_preimage(unsigned))
        out = dict(unsigned)
        out["hub_meta"] = None
        out["auth"] = {
            "alg": SIGNING_ALG,
            "did": self.did(),
            "sig": b64url_encode(sig),
        }
        return out


def verify_envelope(envelope: dict[str, Any]) -> bool:
    if envelope.get("azp") != AZP_VERSION:
        return False
    auth = envelope.get("auth") or {}
    if auth.get("alg") != SIGNING_ALG:
        return False
    if auth.get("did") != (envelope.get("from") or {}).get("did"):
        return False
    try:
        pubkey_bytes = ed25519_pubkey_from_did(auth["did"])
        pub = Ed25519PublicKey.from_public_bytes(pubkey_bytes)
        sig = b64url_decode(auth["sig"])
        pub.verify(sig, signing_preimage(envelope))
        return True
    except (InvalidSignature, ValueError, KeyError):
        return False
