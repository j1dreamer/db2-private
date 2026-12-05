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
