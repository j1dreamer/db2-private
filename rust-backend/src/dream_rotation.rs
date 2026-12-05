//! Visible Dreamland rewards rotated independently by item category.
use crate::{activity_config, catalog, drops, inventory_grant::Entities};
use serde_json::{json, Map, Value};
use std::path::Path;
#[derive(Debug)]
pub enum RotationError {
    Invalid,
    Overflow,
}
const EXTRA: [&str; 11] = [
    "fragment",
    "fruitFragment",
    "shipFragment",
    "stone",
    "fruit",
    "starSign",
    "evolutionItem",
    "artifact",
    "capsule",
    "treasure",
    "ship",
];
const SEEDS: [&str; 12] = [
    "333x1",
    "50670x10",
    "102x500",
    "341x3",
    "120x2",
    "20001x10",
    "50680x10",
    "325x1",
    "119x2",
    "21001x10",
    "50320x10",
    "60007x100",
];
pub fn default_tile(pos: usize) -> Result<&'static str, RotationError> {
    if pos == 0 {
        return Err(RotationError::Invalid);
    }
    Ok(SEEDS[(pos - 1) % SEEDS.len()])
}
fn rewards(rows: &[(i64, i64)]) -> Value {
    json!(rows
        .iter()
        .map(|(id, n)| json!({"entityId":id,"count":n,"extra":{}}))
        .collect::<Vec<_>>())
}
pub fn defaults(root: &Path, entities: &Entities) -> Result<Value, RotationError> {
    let mut heroes = catalog::table(root, "soul")
        .map_err(|_| RotationError::Invalid)?
        .into_iter()
        .filter(|r| r["star"].as_i64().unwrap_or(0) >= 3)
        .map(|r| r["kindId"].as_i64().ok_or(RotationError::Invalid))
        .collect::<Result<Vec<_>, _>>()?;
    heroes.sort_unstable();
    heroes.dedup();
    let mut artifacts: Vec<i64> = entities
        .iter()
        .filter(|(_, r)| r["type"] == "artifactFragment" && r["color"].as_i64().unwrap_or(0) >= 5)
        .map(|(id, _)| *id)
        .collect();
    artifacts.sort_unstable();
    let mut extra = Map::new();
    for typ in EXTRA {
        let mut ids: Vec<i64> = entities
            .iter()
            .filter(|(_, r)| r["type"] == typ)
            .map(|(id, _)| *id)
            .collect();
        ids.sort_unstable();
        extra.insert(typ.into(), json!(ids));
    }
    Ok(
        json!({"enabled":true,"step":604800,"heroes":heroes,"artifacts":artifacts,"boxes":rewards(&[(311,1),(312,1),(313,1),(314,1),(315,1),(321,1),(322,1),(323,1),(324,1),(325,1),(331,1),(332,1),(341,1),(342,1),(343,1),(354,1),(702,1),(712,1),(729,1),(730,1)]),"tickets":rewards(&[(101,100000),(102,500),(93,50),(119,2),(120,2),(91,2),(92,2),(61003,2),(94,2),(95,1),(113,2),(114,1),(117,1),(1,500),(2,200),(60007,100)]),"materials":rewards(&[(20001,30),(20002,10),(20003,3),(21001,30),(21002,10),(21003,3),(23001,30),(23002,20)]),"extra":extra}),
    )
}
/// Merge persisted rotation settings into the defaults as the Python server does.
pub fn config(defaults: &Value, rotation: &Value) -> Result<Value, RotationError> {
    let mut cfg = defaults
        .as_object()
        .cloned()
        .ok_or(RotationError::Invalid)?;
    if !rotation.is_null() {
        for (k, v) in rotation.as_object().ok_or(RotationError::Invalid)? {
            cfg.insert(k.clone(), v.clone());
        }
    }
    Ok(Value::Object(cfg))
}
/// Apply a rotation to an existing board without modifying it on error.
pub fn apply(
    board: &mut Value,
    cfg: &Value,
    entities: &Entities,
    now_seconds: i64,
) -> Result<(), RotationError> {
    if cfg["enabled"] == false {
        return Ok(());
    }
    if cfg["enabled"] != true {
        return Err(RotationError::Invalid);
    }
    let step = cfg["step"]
        .as_i64()
        .filter(|s| *s > 0)
        .ok_or(RotationError::Invalid)?;
    let period = now_seconds
        .checked_add(25_200 + 3 * 86_400)
        .ok_or(RotationError::Overflow)?
        .div_euclid(step);
    let mut copy = board.clone();
    let map = copy.as_object_mut().ok_or(RotationError::Invalid)?;
    for (pos, value) in map.iter_mut() {
        if *value == "event" {
            continue;
        }
        let position = pos
            .parse::<i64>()
            .ok()
            .filter(|p| (1..=58).contains(p))
            .ok_or(RotationError::Invalid)?;
        let rows = drops::description(value).map_err(|_| RotationError::Invalid)?;
        let mut result = Vec::new();
        for (index, mut row) in rows.into_iter().enumerate() {
            let id = row["entityId"].as_i64().ok_or(RotationError::Invalid)?;
            let entity = entities.get(id).map_err(|_| RotationError::Invalid)?;
            let typ = entity["type"].as_str().ok_or(RotationError::Invalid)?;
            let pool = if typ == "soul" {
                &cfg["heroes"]
            } else if typ == "artifactFragment" || id == 333 {
                &cfg["artifacts"]
            } else if typ == "box" {
                &cfg["boxes"]
            } else if typ == "money" {
                &cfg["tickets"]
            } else if typ == "consumables" {
                &cfg["materials"]
            } else {
                &cfg["extra"][typ]
            };
            if let Some(pool) = pool.as_array().filter(|v| !v.is_empty()) {
                let offset = period
                    .checked_add(position)
                    .and_then(|v| v.checked_add(index as i64))
                    .ok_or(RotationError::Overflow)?
                    .rem_euclid(pool.len() as i64) as usize;
                let picked = &pool[offset];
                if picked.is_object() {
                    row = picked.clone();
                } else {
                    row["entityId"] = json!(picked.as_i64().ok_or(RotationError::Invalid)?);
                    if id == 333 {
                        row["count"] = json!(20);
                    }
                }
            }
            result.push(row);
        }
        *value = json!(
            activity_config::description(&json!(result)).map_err(|_| RotationError::Invalid)?
        );
    }
    *board = copy;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn default_board_matches_python_over_two_weeks() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("tables");
        let entities = Entities::load(&root).unwrap();
        let cfg = defaults(&root, &entities).unwrap();
        let cases: Value =
            serde_json::from_str(include_str!("../tests/fixtures/dream_rotation_python.json"))
                .unwrap();
        for case in cases.as_array().unwrap() {
            let mut board = case["board"].clone();
            apply(&mut board, &cfg, &entities, case["now"].as_i64().unwrap()).unwrap();
            assert_eq!(board, case["result"]);
        }
    }
    #[test]
    fn failed_rotation_leaves_board_unchanged() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("tables");
        let entities = Entities::load(&root).unwrap();
        let mut board = json!({"1":"99999999x1"});
        let before = board.clone();
        assert!(apply(
            &mut board,
            &defaults(&root, &entities).unwrap(),
            &entities,
            1700000000
        )
        .is_err());
        assert_eq!(board, before);
    }
    #[test]
    fn configured_category_pools_match_python() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("tables");
        let entities = Entities::load(&root).unwrap();
        let case: Value = serde_json::from_str(include_str!(
            "../tests/fixtures/dream_rotation_custom_python.json"
        ))
        .unwrap();
        let merged = config(&defaults(&root, &entities).unwrap(), &case["config"]).unwrap();
        let mut board = case["board"].clone();
        apply(
            &mut board,
            &merged,
            &entities,
            case["now"].as_i64().unwrap(),
        )
        .unwrap();
        assert_eq!(board, case["result"]);
    }
}
