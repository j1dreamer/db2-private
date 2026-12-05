//! Atomic ship level, star and skill progression.
use crate::{
    catalog, inventory,
    inventory_grant::{self, Entities},
};
use serde_json::{json, Map, Value};
use std::{collections::HashMap, path::Path};
#[derive(Debug)]
pub enum ShipError {
    InvalidItem,
    InvalidAction,
    MaxLevel,
    MaxStar,
    MaxSkill,
    NoAttempts,
    Insufficient,
    Data,
}
pub struct ShipProgress {
    experience: HashMap<i64, i64>,
    skill_cost: HashMap<i64, i64>,
    vip: HashMap<i64, i64>,
}
impl ShipProgress {
    pub fn load(root: &Path) -> Result<Self, ShipError> {
        fn by_level(rows: Vec<Value>, field: &str) -> Result<HashMap<i64, i64>, ShipError> {
            rows.into_iter()
                .map(|r| {
                    Ok((
                        r["level"].as_i64().ok_or(ShipError::Data)?,
                        r[field].as_i64().ok_or(ShipError::Data)?,
                    ))
                })
                .collect()
        }
        Ok(Self {
            experience: by_level(
                catalog::table(root, "experience").map_err(|_| ShipError::Data)?,
                "shipExp",
            )?,
            skill_cost: by_level(
                catalog::table(root, "cost").map_err(|_| ShipError::Data)?,
                "skillUpgradeCoin",
            )?,
            vip: by_level(
                catalog::table(root, "vip").map_err(|_| ShipError::Data)?,
                "shipUpgradeLevelTimes",
            )?,
        })
    }
    pub fn apply(
        &self,
        entities: &Entities,
        player: &mut Value,
        index: i64,
        action: &str,
        args: &Map<String, Value>,
        now: i64,
    ) -> Result<(), ShipError> {
        let item = player
            .pointer("/bag/items")
            .and_then(|v| v.get(index.to_string()))
            .ok_or(ShipError::InvalidItem)?;
        let expiry = item["expireTime"].as_i64().unwrap_or(0);
        if expiry != 0 && expiry < now {
            return Err(ShipError::InvalidItem);
        }
        let kind = item["kindId"].as_i64().ok_or(ShipError::Data)?;
        let row = entities.get(kind).map_err(|_| ShipError::InvalidItem)?;
        if row["type"] != "ship" {
            return Err(ShipError::InvalidItem);
        }
        let cfg = entities
            .constants()
            .pointer("/server/SHIP/CONSTS")
            .ok_or(ShipError::Data)?;
        let max = cfg["MAX_LEVEL"].as_i64().ok_or(ShipError::Data)?;
        let mut level = field(item, "level")?;
        let mut star = field(item, "star")?;
        let mut skill = field(item, "skillLevel")?;
        let mut exp = field(item, "experience")?;
        let mut next = field(item, "nextLevelExp")?;
        if level < 1 || star < 1 || skill < 1 || next <= 0 {
            return Err(ShipError::Data);
        }
        let mut p = player.clone();
        match action {
            "upgradeShipStar" => {
                if star >= field(cfg, "MAX_STAR")? || level != max {
                    return Err(ShipError::MaxStar);
                }
                let frag = field(row, "fragmentId")?;
                consume(&mut p, frag, 50, now)?;
                star += 1;
                level = 1;
                exp = 0;
                next = *self.experience.get(&level).ok_or(ShipError::Data)?;
            }
            "upgradeShipSkill" => {
                if skill
                    >= star
                        .checked_mul(field(cfg, "STAR_MAX_LEVEL_SCALE")?)
                        .ok_or(ShipError::Data)?
                {
                    return Err(ShipError::MaxSkill);
                }
                let cost = self
                    .skill_cost
                    .get(&skill)
                    .ok_or(ShipError::Data)?
                    .checked_mul(5)
                    .ok_or(ShipError::Data)?;
                consume(&mut p, 101, cost, now)?;
                consume(
                    &mut p,
                    102,
                    skill.checked_mul(3).ok_or(ShipError::Data)?,
                    now,
                )?;
                skill += 1;
            }
            "upgradeShip" | "addShipExperience" => {
                if level >= max {
                    return Err(ShipError::MaxLevel);
                }
                let amount = if action == "upgradeShip" {
                    let vip = field(&p["vip"], "level")?;
                    let spent = p["vip"]["shipUpgradeLevelTimes"].as_i64().unwrap_or(0);
                    if spent >= *self.vip.get(&vip).ok_or(ShipError::Data)? {
                        return Err(ShipError::NoAttempts);
                    }
                    let missing = next
                        .checked_sub(exp)
                        .filter(|n| *n >= 0)
                        .ok_or(ShipError::Data)?;
                    let cost = ((field(cfg, "UPGRADE_COST_GEM")? as f64) * (missing as f64)
                        / (next as f64))
                        .ceil() as i64;
                    consume(&mut p, 102, cost, now)?;
                    p["vip"]["shipUpgradeLevelTimes"] = json!(spent + 1);
                    missing
                } else {
                    let n = args
                        .get("experience")
                        .and_then(Value::as_i64)
                        .filter(|n| (1..=10_000_000).contains(n))
                        .ok_or(ShipError::InvalidAction)?;
                    consume(&mut p, field(cfg, "ADD_EXP_COST_ENTITY_ID")?, n, now)?;
                    n
                };
                exp = exp.checked_add(amount).ok_or(ShipError::Data)?;
                while level < max && exp >= next {
                    exp -= next;
                    level += 1;
                    next = *self
                        .experience
                        .get(&level)
                        .filter(|n| **n > 0)
                        .ok_or(ShipError::Data)?;
                }
                if level == max {
                    exp = 0;
                }
            }
            _ => return Err(ShipError::InvalidAction),
        }
        let target = p
            .pointer_mut("/bag/items")
            .and_then(|v| v.get_mut(index.to_string()))
            .ok_or(ShipError::InvalidItem)?;
        target["level"] = json!(level);
        target["star"] = json!(star);
        target["skillLevel"] = json!(skill);
        target["experience"] = json!(exp);
        target["nextLevelExp"] = json!(next);
        inventory_grant::ship_attrs(target, row).map_err(|_| ShipError::Data)?;
        *player = p;
        Ok(())
    }
}
fn field(v: &Value, k: &str) -> Result<i64, ShipError> {
    v[k].as_i64().ok_or(ShipError::Data)
}
fn consume(p: &mut Value, k: i64, n: i64, now: i64) -> Result<(), ShipError> {
    inventory::consume(p, k, n, now).map_err(|_| ShipError::Insufficient)
}
