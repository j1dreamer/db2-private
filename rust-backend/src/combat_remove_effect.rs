//! Sequential queries for the `removeBuff` special effect. Each query must be
//! executed before fetching the next one because clear callbacks mutate buffs.
use serde_json::{json, Value};
#[derive(Debug)]
pub enum RemoveError {
    Invalid,
    Unsupported,
}
pub struct RemovalSequence {
    ids: Vec<Value>,
    index: usize,
    effect_type: Option<Value>,
}
impl RemovalSequence {
    pub fn new(data: &Value) -> Result<Self, RemoveError> {
        if data["effect"] != "removeBuff" {
            return Err(RemoveError::Unsupported);
        }
        let extra = data["extra"].as_object().ok_or(RemoveError::Invalid)?;
        let ids = match extra.get("buffIds") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(a)) => a.clone(),
            _ => return Err(RemoveError::Invalid),
        };
        let effect_type = extra
            .get("effectType")
            .filter(|v| crate::combat_truth::truth(v))
            .cloned();
        Ok(Self {
            ids,
            index: 0,
            effect_type,
        })
    }
    /// The battle engine queries current buffs for this field/value and clears the
    /// resulting snapshot in order before calling `next_query` again.
    pub fn next_query(&mut self) -> Option<Value> {
        if self.index < self.ids.len() {
            let v = self.ids[self.index].clone();
            self.index += 1;
            return Some(json!(["kindId", v]));
        }
        self.effect_type.take().map(|v| json!(["effectType", v]))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn buff_ids_precede_effect_type_and_keep_duplicates() {
        let mut s = RemovalSequence::new(
            &json!({"effect":"removeBuff","extra":{"buffIds":[10,10,12],"effectType":2}}),
        )
        .unwrap();
        assert_eq!(s.next_query(), Some(json!(["kindId", 10])));
        assert_eq!(s.next_query(), Some(json!(["kindId", 10])));
        assert_eq!(s.next_query(), Some(json!(["kindId", 12])));
        assert_eq!(s.next_query(), Some(json!(["effectType", 2])));
        assert_eq!(s.next_query(), None);
    }
    #[test]
    fn zero_effect_type_has_no_query() {
        let mut s =
            RemovalSequence::new(&json!({"effect":"removeBuff","extra":{"effectType":0}})).unwrap();
        assert_eq!(s.next_query(), None);
    }
}
