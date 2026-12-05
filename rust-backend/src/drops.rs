//! Reward description parsing and weighted drop-table expansion.
use crate::catalog::{self, CatalogError};
use rand::Rng;
use serde_json::{json, Value};
use std::{collections::HashMap, path::Path};
#[derive(Debug)]
pub enum DropError {
    Catalog(CatalogError),
    InvalidDescription,
    InvalidWeights,
    MissingPool,
    ReferenceCycle,
    InvalidRow,
    Overflow,
}
impl From<CatalogError> for DropError {
    fn from(e: CatalogError) -> Self {
        Self::Catalog(e)
    }
}

/// Mirrors item_actions.description. List input passes through unchanged.
pub fn description(text: &Value) -> Result<Vec<Value>, DropError> {
    if text.is_null() || text == "" {
        return Ok(vec![]);
    }
    if let Some(a) = text.as_array() {
        return Ok(a.clone());
    }
    let text = text.as_str().ok_or(DropError::InvalidDescription)?;
    let mut result = Vec::new();
    for entry in text.split(',') {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        let (lhs, count) = entry
            .rsplit_once('x')
            .ok_or(DropError::InvalidDescription)?;
        let count = parse_digits(count)?;
        let parts: Vec<_> = lhs.split('_').collect();
        let kind = parse_digits(parts[0])?;
        let mut extra = serde_json::Map::new();
        if parts.len() == 3 {
            let field = parts[1];
            let mut chars = field.bytes();
            if !chars.next().is_some_and(|b| b.is_ascii_alphabetic())
                || !chars.all(|b| b.is_ascii_alphanumeric())
            {
                return Err(DropError::InvalidDescription);
            }
            extra.insert(field.to_string(), json!(parse_digits(parts[2])?));
        } else if parts.len() != 1 {
            return Err(DropError::InvalidDescription);
        }
        result.push(json!({"entityId":kind,"count":count,"extra":extra}));
    }
    Ok(result)
}
fn parse_digits(s: &str) -> Result<u64, DropError> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(DropError::InvalidDescription);
    }
    s.parse().map_err(|_| DropError::Overflow)
}
fn select(entries: &[Value], below: &mut impl FnMut(u64) -> u64) -> Result<Value, DropError> {
    let weights: Vec<u64> = entries
        .iter()
        .map(|v| {
            v["weight"]
                .as_i64()
                .map(|n| n.max(0) as u64)
                .ok_or(DropError::InvalidRow)
        })
        .collect::<Result<_, _>>()?;
    let total = weights
        .iter()
        .try_fold(0u64, |a, n| a.checked_add(*n))
        .ok_or(DropError::Overflow)?;
    if total == 0 {
        return Err(DropError::InvalidWeights);
    }
    let mut draw = below(total);
    if draw >= total {
        return Err(DropError::InvalidWeights);
    }
    for (row, w) in entries.iter().zip(weights) {
        if draw < w {
            return Ok(row.clone());
        }
        draw -= w;
    }
    Err(DropError::InvalidWeights)
}
/// Expands `_W` weighted and `_R` independent item description entries.
pub fn random_description_with(
    text: &str,
    below: &mut impl FnMut(u64) -> u64,
) -> Result<Vec<Value>, DropError> {
    let mut weighted = Vec::new();
    let mut result = Vec::new();
    for part in text.split(',') {
        let (desc, suffix) = part.rsplit_once('_').ok_or(DropError::InvalidDescription)?;
        let (mode, number) = suffix.split_at(
            suffix
                .char_indices()
                .nth(1)
                .map_or(suffix.len(), |(i, _)| i),
        );
        if !matches!(mode, "W" | "R")
            || number.is_empty()
            || !number.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        {
            return Err(DropError::InvalidDescription);
        }
        let rate = number
            .parse::<f64>()
            .map_err(|_| DropError::InvalidDescription)?;
        if !rate.is_finite() || rate < 0.0 {
            return Err(DropError::InvalidDescription);
        }
        let mut row = description(&json!(desc))?
            .into_iter()
            .next()
            .ok_or(DropError::InvalidDescription)?;
        if mode == "W" {
            let weight = (rate * 1_000_000.0).trunc();
            if weight > i64::MAX as f64 {
                return Err(DropError::Overflow);
            }
            row["weight"] = json!(weight as i64);
            weighted.push(row)
        } else {
            let threshold = (rate * 1_000_000.0).round_ties_even();
            let n = below(1_000_000);
            if n >= 1_000_000 {
                return Err(DropError::InvalidWeights);
            }
            if (n as f64) < threshold {
                result.push(row)
            }
        }
    }
    if !weighted.is_empty() {
        let mut selected = select(&weighted, below)?;
        selected.as_object_mut().unwrap().shift_remove("weight");
        result.push(selected)
    }
    Ok(result)
}
pub fn random_description(text: &str) -> Result<Vec<Value>, DropError> {
    let mut rng = rand::rngs::OsRng;
    random_description_with(text, &mut |n| rng.gen_range(0..n))
}

pub struct DropTables {
    groups: HashMap<i64, Vec<Vec<Value>>>,
}
impl DropTables {
    pub fn load(root: &Path) -> Result<Self, DropError> {
        Self::from_rows(catalog::table(root, "drop")?)
    }
    pub fn from_rows(rows: Vec<Value>) -> Result<Self, DropError> {
        let mut groups: HashMap<i64, Vec<(i64, Vec<Value>)>> = HashMap::new();
        for row in rows {
            let class = row["classId"].as_i64().ok_or(DropError::InvalidRow)?;
            let group = row["groupId"].as_i64().ok_or(DropError::InvalidRow)?;
            let all = groups.entry(class).or_default();
            if let Some((_, values)) = all.iter_mut().find(|(g, _)| *g == group) {
                values.push(row)
            } else {
                all.push((group, vec![row]))
            }
        }
        Ok(Self {
            groups: groups
                .into_iter()
                .map(|(id, groups)| (id, groups.into_iter().map(|(_, v)| v).collect()))
                .collect(),
        })
    }
    pub fn draw(&self, class: i64) -> Result<Vec<Value>, DropError> {
        let mut rng = rand::rngs::OsRng;
        self.draw_with(class, &mut |n| rng.gen_range(0..n))
    }
    pub fn draw_with(
        &self,
        class: i64,
        below: &mut impl FnMut(u64) -> u64,
    ) -> Result<Vec<Value>, DropError> {
        let mut out = Vec::new();
        self.expand(class, 0, 1, below, &mut out)?;
        Ok(out)
    }
    fn expand(
        &self,
        class: i64,
        depth: u32,
        multiplier: i64,
        below: &mut impl FnMut(u64) -> u64,
        out: &mut Vec<Value>,
    ) -> Result<(), DropError> {
        if depth > 12 {
            return Err(DropError::ReferenceCycle);
        }
        let groups = self.groups.get(&class).ok_or(DropError::MissingPool)?;
        for entries in groups {
            let row = select(entries, below)?;
            let n = row["count"].as_i64().ok_or(DropError::InvalidRow)?;
            if n < 0 {
                return Err(DropError::InvalidRow);
            }
            let quantity = if n == 0 { 1 } else { n }
                .checked_mul(multiplier)
                .ok_or(DropError::Overflow)?;
            let ref_id = row["refClassId"].as_i64().ok_or(DropError::InvalidRow)?;
            let entity = row["entityId"].as_i64().ok_or(DropError::InvalidRow)?;
            if ref_id != 0 {
                self.expand(ref_id, depth + 1, quantity, below, out)?
            } else if entity != 0 {
                let extra = if row["extra"].is_object() {
                    row["extra"].clone()
                } else {
                    json!({})
                };
                out.push(json!({"entityId":entity,"count":quantity,"extra":extra}));
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn descriptions_and_invalid_input() {
        assert_eq!(
            description(&json!("101x3,1001_star_3x2")).unwrap(),
            vec![
                json!({"entityId":101,"count":3,"extra":{}}),
                json!({"entityId":1001,"count":2,"extra":{"star":3}})
            ]
        );
        assert!(description(&json!("1_star_x2")).is_err());
        assert!(description(&json!("1x2,xxx")).is_err());
    }
    #[test]
    fn recursive_drops_and_cycle_limit() {
        let rows = vec![
            json!({"classId":1,"groupId":1,"weight":1,"count":3,"refClassId":2,"entityId":0}),
            json!({"classId":2,"groupId":1,"weight":1,"count":0,"refClassId":0,"entityId":123,"extra":null}),
        ];
        let t = DropTables::from_rows(rows).unwrap();
        assert_eq!(
            t.draw_with(1, &mut |_| 0).unwrap(),
            vec![json!({"entityId":123,"count":3,"extra":{}})]
        );
        let t = DropTables::from_rows(vec![
            json!({"classId":1,"groupId":1,"weight":1,"count":1,"refClassId":1,"entityId":0}),
        ])
        .unwrap();
        assert!(matches!(
            t.draw_with(1, &mut |_| 0),
            Err(DropError::ReferenceCycle)
        ));
    }
}
