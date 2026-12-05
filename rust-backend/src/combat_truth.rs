//! JavaScript truthiness for JSON values loaded from the original game tables.
use serde_json::Value;
pub fn truth(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(value) => *value,
        Value::Number(value) => value.as_f64().is_some_and(|n| n != 0.0),
        Value::String(value) => !value.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}
/// Scalar equality used by the original getBuffBy (`==`).
pub fn loose_equal(a: &Value, b: &Value) -> bool {
    if a == b {
        return true;
    }
    fn number(v: &Value) -> Option<f64> {
        match v {
            Value::Number(n) => n.as_f64(),
            Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
            Value::String(s) => {
                if s.trim().is_empty() {
                    Some(0.0)
                } else {
                    s.trim().parse().ok()
                }
            }
            _ => None,
        }
    }
    matches!((number(a),number(b)),(Some(x),Some(y)) if x==y)
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn json_truth_matches_game() {
        for x in [json!(null), json!(false), json!(0), json!(0.0), json!("")] {
            assert!(!truth(&x))
        }
        for x in [
            json!(true),
            json!(1),
            json!(-1),
            json!("0"),
            json!([]),
            json!({}),
        ] {
            assert!(truth(&x))
        }
    }
}
