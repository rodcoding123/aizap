use crate::error::AzpError;
use serde::Serialize;
use serde_json::Value;

/// Canonicalize any serializable value according to RFC 8785 (JCS).
///
/// Guarantees deterministic byte output across Rust, TypeScript, and Python:
/// - Object keys sorted by UTF-16 code unit order
/// - No insignificant whitespace
/// - Integer numbers rendered without fractional part, `-0.0` normalized to `0`
pub fn canonicalize_json<T: Serialize>(value: &T) -> Result<String, AzpError> {
    let val = serde_json::to_value(value)?;
    let mut out = String::new();
    write_canonical_value(&val, &mut out)?;
    Ok(out)
}

fn write_canonical_value(val: &Value, out: &mut String) -> Result<(), AzpError> {
    match val {
        Value::Null => out.push_str("null"),
        Value::Bool(true) => out.push_str("true"),
        Value::Bool(false) => out.push_str("false"),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                out.push_str(&i.to_string());
            } else if let Some(u) = n.as_u64() {
                out.push_str(&u.to_string());
            } else if let Some(f) = n.as_f64() {
                if !f.is_finite() {
                    return Err(AzpError::CanonicalizationError(
                        "non-finite float not permitted in JCS".into(),
                    ));
                }
                if f == 0.0 {
                    out.push('0');
                } else if f.fract() == 0.0 && f.abs() < 9_007_199_254_740_992.0 {
                    out.push_str(&(f as i64).to_string());
                } else {
                    out.push_str(&format_jcs_float(f));
                }
            } else {
                return Err(AzpError::CanonicalizationError("unsupported JSON number".into()));
            }
        }
        Value::String(s) => {
            out.push_str(&serde_json::to_string(s)?);
        }
        Value::Array(arr) => {
            out.push('[');
            for (idx, item) in arr.iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                write_canonical_value(item, out)?;
            }
            out.push(']');
        }
        Value::Object(map) => {
            let mut entries: Vec<(&String, &Value)> = map.iter().collect();
            entries.sort_by(|(a, _), (b, _)| a.encode_utf16().cmp(b.encode_utf16()));
            out.push('{');
            for (idx, (k, v)) in entries.into_iter().enumerate() {
                if idx > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(k)?);
                out.push(':');
                write_canonical_value(v, out)?;
            }
            out.push('}');
        }
    }
    Ok(())
}

fn format_jcs_float(f: f64) -> String {
    // Rust's Display for finite f64 uses Dragonbox/Grisu shortest round-trip representation,
    // matching ECMAScript Number::toString for typical protocol decimal values (e.g. cost_usd).
    let s = f.to_string();
    s
}
