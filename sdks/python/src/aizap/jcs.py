from __future__ import annotations

import json
import math
from typing import Any


def canonicalize_json(value: Any) -> str:
    """RFC 8785 JSON Canonicalization Scheme (JCS), byte-identical to Rust and TypeScript."""
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, int):
        return str(value)
    if isinstance(value, float):
        if not math.isfinite(value):
            raise ValueError("Non-finite float not permitted in JCS")
        if value == 0.0:
            return "0"
        if value.is_integer() and abs(value) < 9_007_199_254_740_992:
            return str(int(value))
        return json.dumps(value)
    if isinstance(value, str):
        return json.dumps(value, ensure_ascii=False)
    if isinstance(value, (list, tuple)):
        return "[" + ",".join(canonicalize_json(v) for v in value) + "]"
    if isinstance(value, dict):
        items = sorted(value.items(), key=lambda kv: str(kv[0]).encode("utf-16-be"))
        pairs = [f"{json.dumps(str(k), ensure_ascii=False)}:{canonicalize_json(v)}" for k, v in items]
        return "{" + ",".join(pairs) + "}"
    raise TypeError(f"Unsupported type for JCS canonicalization: {type(value)!r}")
