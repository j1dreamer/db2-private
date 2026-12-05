//! Reward plans for stages, preserving the private server's drop rules.
use crate::{catalog, drops::DropTables};
use rand::Rng;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};
#[derive(Debug)]
pub enum MapRewardError {
    Data,
    Drop,
    Overflow,
}
pub struct MapRewards {
    types: HashMap<i64, i64>,
    daily: HashMap<i64, Vec<i64>>,
    drops: DropTables,
}
impl MapRewards {
    pub fn load(root: &Path) -> Result<Self, MapRewardError> {
        let big = catalog::table(root, "bmap").map_err(|_| MapRewardError::Data)?;
        let types: HashMap<i64, i64> = big
            .iter()
            .filter_map(|r| {
                let typ = r["type"].as_i64()?;
                if !(1..=6).contains(&typ) {
                    return None;
                }
                Some((r["kindId"].as_i64()?, typ))
            })
            .collect();
        let daily: HashSet<i64> = types
            .iter()
            .filter_map(|(id, t)| if (3..=5).contains(t) { Some(*id) } else { None })
            .collect();
        let mobs: HashMap<i64, Value> = catalog::table(root, "mob")
            .map_err(|_| MapRewardError::Data)?
            .into_iter()
            .filter_map(|r| Some((r["kindId"].as_i64()?, r)))
            .collect();
        let mut classes = HashMap::new();
        for map in catalog::table(root, "smap").map_err(|_| MapRewardError::Data)? {
            let Some(big) = map["bmapId"].as_i64() else {
                continue;
            };
            if !daily.contains(&big) {
                continue;
            }
            let id = map["kindId"].as_i64().ok_or(MapRewardError::Data)?;
            let mut values = Vec::new();
            for key in ["mobZone1", "mobZone2"] {
                if let Some(zone) = map[key].as_array() {
                    for mob in zone {
                        let id = mob.as_i64().ok_or(MapRewardError::Data)?;
                        let m = mobs.get(&id).ok_or(MapRewardError::Data)?;
                        if let Some(c) = m["dropClassId"].as_i64().filter(|v| *v != 0) {
                            values.push(c);
                        }
                    }
                }
            }
            classes.insert(id, values);
        }
        Ok(Self {
            types,
            daily: classes,
            drops: DropTables::load(root).map_err(|_| MapRewardError::Data)?,
        })
    }
    pub fn plan_with(
        &self,
        map: &Value,
        below: &mut impl FnMut(u64) -> u64,
    ) -> Result<Vec<Value>, MapRewardError> {
        let id = map["kindId"].as_i64().ok_or(MapRewardError::Data)?;
        let bmap = map["bmapId"].as_i64().ok_or(MapRewardError::Data)?;
        let normal = self.types.get(&bmap).is_some_and(|x| *x == 1 || *x == 2);
        let mut result = Vec::new();
        let empty = Vec::new();
        let ids = map["specifyDropEntityIds"].as_array().unwrap_or(&empty);
        let vals = map["specifyDropValues"].as_array().unwrap_or(&empty);
        for (entity, value) in ids.iter().zip(vals) {
            let kind = entity.as_i64().ok_or(MapRewardError::Data)?;
            let v = value.as_f64().ok_or(MapRewardError::Data)?;
            if kind != 0 && v > 0.0 {
                let count = if normal {
                    3
                } else {
                    (v as i64).checked_mul(10).ok_or(MapRewardError::Overflow)?
                };
                result.push(json!({"entityId":kind,"count":count,"extra":{}}));
            }
        }
        if let Some(classes) = self.daily.get(&id) {
            for class in classes {
                for mut r in self
                    .drops
                    .draw_with(*class, below)
                    .map_err(|_| MapRewardError::Drop)?
                {
                    if !normal {
                        r["count"] = json!(r["count"]
                            .as_i64()
                            .ok_or(MapRewardError::Data)?
                            .checked_mul(10)
                            .ok_or(MapRewardError::Overflow)?)
                    }
                    result.push(r);
                }
            }
        }
        let choice = below(4);
        if choice >= 4 {
            return Err(MapRewardError::Data);
        }
        let letter = [125, 145, 151, 157][choice as usize];
        for kind in [121, 124, letter] {
            let count = if normal {
                let n = below(3);
                if n >= 3 {
                    return Err(MapRewardError::Data);
                }
                n + 1
            } else {
                1
            };
            result.push(json!({"entityId":kind,"count":count,"extra":{}}));
        }
        Ok(result)
    }
    pub fn plan(&self, map: &Value) -> Result<Vec<Value>, MapRewardError> {
        let mut rng = rand::rngs::OsRng;
        self.plan_with(map, &mut |n| rng.gen_range(0..n))
    }
}
