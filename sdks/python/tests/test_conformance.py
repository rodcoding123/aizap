import json
from pathlib import Path

import pytest

from aizap import (
    AgentKeypair,
    canonicalize_json,
    derive_phone_from_did,
    parse_phone_number,
    phone_from_body,
    verify_envelope,
)

VECTORS = json.loads(
    (Path(__file__).resolve().parents[3] / "spec" / "azp" / "v0.1" / "vectors" / "conformance.json").read_text(
        encoding="utf-8"
    )
)


def test_phone_vectors():
    for item in VECTORS["phone_vectors"]["valid"]:
        assert phone_from_body(item["body"]) == item["phone"]
        assert parse_phone_number(item["phone"]) == item["phone"]
    for bad in VECTORS["phone_vectors"]["invalid"]:
        with pytest.raises(ValueError):
            parse_phone_number(bad)


def test_jcs_vectors():
    for item in VECTORS["jcs_vectors"]:
        assert canonicalize_json(item["input"]) == item["expected"]


def test_envelope_signature_matches_rust_and_typescript():
    ev = VECTORS["envelope_vector"]
    kp = AgentKeypair.from_seed_hex(ev["seed_hex"])
    assert kp.pubkey_b64() == ev["pubkey_b64"]
    assert kp.did() == ev["did"]
    assert derive_phone_from_did(kp.did()) == ev["phone"]

    rust_env = ev["envelope"]
    assert verify_envelope(rust_env) is True

    unsigned = {k: v for k, v in rust_env.items() if k not in ("auth", "hub_meta")}
    re_signed = kp.sign_envelope(unsigned)
    assert re_signed["auth"]["sig"] == rust_env["auth"]["sig"]

    tampered = dict(rust_env)
    tampered["routing"] = dict(rust_env["routing"], hop_count=99)
    assert verify_envelope(tampered) is False
