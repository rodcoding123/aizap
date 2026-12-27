/**
 * RFC 8785 JSON Canonicalization Scheme (JCS)
 * Produces deterministic UTF-8 JSON matching Rust `azp-protocol::canonicalize_json` byte-for-byte.
 */
export function canonicalizeJson(value: unknown): string {
  if (value === null || value === undefined) {
    return "null";
  }
  const t = typeof value;
  if (t === "boolean") {
    return value ? "true" : "false";
  }
  if (t === "number") {
    const n = value as number;
    if (!Number.isFinite(n)) {
      throw new Error("Non-finite numbers are not allowed in JCS");
    }
    if (Object.is(n, -0) || n === 0) {
      return "0";
    }
    return JSON.stringify(n);
  }
  if (t === "string") {
    return JSON.stringify(value);
  }
  if (Array.isArray(value)) {
    return "[" + value.map((item) => canonicalizeJson(item)).join(",") + "]";
  }
  if (t === "object") {
    const obj = value as Record<string, unknown>;
    const keys = Object.keys(obj)
      .filter((k) => obj[k] !== undefined)
      .sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
    const pairs = keys.map((k) => `${JSON.stringify(k)}:${canonicalizeJson(obj[k])}`);
    return `{${pairs.join(",")}}`;
  }
  throw new Error(`Unsupported JCS value type: ${t}`);
}
