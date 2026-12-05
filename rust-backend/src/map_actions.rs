//! Chapter star chests and special-map purchase; battle operations are separate.
use crate::{catalog, drops, inventory, rewards::Rewards};
use serde_json::{json, Map, Value};
use std::{collections::HashMap, path::Path};
#[derive(Debug)]
pub enum MapActionError {
    Invalid,
    Data,
    Insufficient,
}
pub struct MapActions {
    big: HashMap<i64, Value>,
    small: Vec<Value>,
    vip: HashMap<i64, Value>,
}
fn n(v: &Value, k: &str) -> Result<i64, MapActionError> {
    v[k].as_i64().ok_or(MapActionError::Data)
}
impl MapActions {
    pub fn load(root: &Path) -> Result<Self, MapActionError> {
        let big = catalog::table(root, "bmap")
            .map_err(|_| MapActionError::Data)?
            .into_iter()
            .filter(|r| r["type"].as_i64().is_some_and(|v| (1..=6).contains(&v)))
            .map(|r| Ok((n(&r, "kindId")?, r)))
            .collect::<Result<_, MapActionError>>()?;
        let small = catalog::table(root, "smap").map_err(|_| MapActionError::Data)?;
        let vip = catalog::table(root, "vip")
            .map_err(|_| MapActionError::Data)?
            .into_iter()
            .map(|r| Ok((n(&r, "level")?, r)))
            .collect::<Result<_, MapActionError>>()?;
        Ok(Self { big, small, vip })
    }
    pub fn apply(
        &self,
        rewards: &Rewards,
        p: &mut Value,
        action: &str,
        args: &Map<String, Value>,
        settings: &Value,
        now: i64,
    ) -> Result<Value, MapActionError> {
        let mut copy = p.clone();
        let constants = rewards.entities.constants();
        let mut temp = Map::new();
        match action {
            "buyMapType5Times" => {
                if n(&copy, "level")? < n(&constants["client"]["CONSTS"]["UNLOCK_LEVEL"], "SIX")? {
                    return Err(MapActionError::Invalid);
                }
                let vip = &copy["vip"];
                let lvl = n(vip, "level")?;
                let times = vip
                    .get("buyMapType5Times")
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                let max = n(
                    self.vip.get(&lvl).ok_or(MapActionError::Data)?,
                    "buyMapType5TimesTimes",
                )?;
                if times < 0 || times >= max {
                    return Err(MapActionError::Invalid);
                }
                let costs = constants["server"]["MAP"]["CONSTS"]["BUY_MAP_TYPE5_TIMES_COST_GEMS"]
                    .as_array()
                    .filter(|v| !v.is_empty())
                    .ok_or(MapActionError::Data)?;
                let cost = costs[((times + 1) as usize).min(costs.len() - 1)]
                    .as_i64()
                    .ok_or(MapActionError::Data)?;
                inventory::consume(&mut copy, 102, cost, now)
                    .map_err(|_| MapActionError::Insufficient)?;
                copy["vip"]["buyMapType5Times"] = json!(times + 1);
            }
            "receiveBmapAward" => {
                let arg = |k: &str| {
                    args.get(k)
                        .and_then(Value::as_i64)
                        .filter(|v| (1..=1_000_000_000).contains(v))
                        .ok_or(MapActionError::Invalid)
                };
                let id = arg("bmapId")?;
                let threshold = arg("star")?;
                let needs = constants["server"]["MAP"]["CONSTS"]["NORMAL_TYPE_BOX_NEED_STARS"]
                    .as_array()
                    .ok_or(MapActionError::Data)?;
                let idx = needs
                    .iter()
                    .position(|v| v.as_i64() == Some(threshold))
                    .ok_or(MapActionError::Invalid)?;
                let bmap = self.big.get(&id).ok_or(MapActionError::Invalid)?;
                let typ = n(bmap, "type")?;
                let mut total = 0i64;
                for map in &self.small {
                    if map["bmapId"].as_i64() != Some(id)
                        || !(map["repeatable"].as_bool().unwrap_or(false)
                            || map["repeatable"].as_i64().is_some_and(|n| n != 0))
                    {
                        continue;
                    }
                    let sid = n(map, "kindId")?;
                    total += copy["smapStarMap"][typ.to_string()][id.to_string()][sid.to_string()]
                        .as_i64()
                        .unwrap_or(0);
                }
                if total < threshold
                    || copy["bmapBoxReceivedMap"][id.to_string()][threshold.to_string()]
                        .as_bool()
                        .unwrap_or(false)
                {
                    return Err(MapActionError::Invalid);
                }
                let box_key = format!("box{}", idx + 1);
                let desc = bmap
                    .get(&box_key)
                    .filter(|v| !v.is_null())
                    .cloned()
                    .unwrap_or(json!(""));
                let mut plan = drops::description(&desc).map_err(|_| MapActionError::Data)?;
                let has_boxes = (1..=3).any(|i| {
                    bmap.get(format!("box{i}"))
                        .and_then(Value::as_str)
                        .is_some_and(|s| !s.is_empty())
                });
                if has_boxes {
                    let key = format!("stars{threshold}");
                    let mut bonus = settings
                        .get(&key)
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    if threshold == 14 || threshold == 21 {
                        bonus.retain(|r| !matches!(r["entityId"].as_i64(), Some(1 | 2)));
                        bonus.push(json!({"entityId":1,"count":if threshold==14{10000}else{20000},"extra":{}}));
                    }
                    plan.extend(bonus);
                }
                let earned = rewards
                    .grant(&mut copy, &plan, now)
                    .map_err(|_| MapActionError::Data)?;
                let groups = copy["bmapBoxReceivedMap"]
                    .as_object_mut()
                    .ok_or(MapActionError::Data)?;
                let row = groups
                    .entry(id.to_string())
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .ok_or(MapActionError::Data)?;
                row.insert(threshold.to_string(), json!(true));
                temp.insert("entityCountMap".into(), earned);
            }
            _ => return Err(MapActionError::Invalid),
        }
        *p = copy;
        Ok(Value::Object(temp))
    }
}
