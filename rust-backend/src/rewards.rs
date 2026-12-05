//! Atomic reward grants, including new heroes and duplicate hero conversion.
use crate::{
    catalog::{self, CatalogError},
    inventory,
    inventory_grant::{self, Entities, GrantError},
    progression::InitialProgress,
};
use num_bigint::BigInt;
use serde_json::{json, Map, Number, Value};
use std::{collections::HashMap, path::Path, str::FromStr};
#[derive(Debug)]
pub enum RewardError {
    Catalog(CatalogError),
    Inventory(GrantError),
    InvalidProfile,
    InvalidReward,
    UnsupportedRole,
    Overflow,
}
impl From<CatalogError> for RewardError {
    fn from(e: CatalogError) -> Self {
        Self::Catalog(e)
    }
}
impl From<GrantError> for RewardError {
    fn from(e: GrantError) -> Self {
        Self::Inventory(e)
    }
}
pub struct Rewards {
    pub entities: Entities,
    pub shop_rows: Vec<Value>,
    pub dream_defaults: Value,
    experience: HashMap<i64, Value>,
    vip: HashMap<i64, Value>,
    souls: HashMap<i64, i64>,
    progression: InitialProgress,
}
impl Rewards {
    pub fn load(root: &Path) -> Result<Self, RewardError> {
        fn by_level(rows: Vec<Value>) -> Result<HashMap<i64, Value>, RewardError> {
            rows.into_iter()
                .map(|v| Ok((v["level"].as_i64().ok_or(RewardError::InvalidProfile)?, v)))
                .collect()
        }
        let entities = Entities::load(root)?;
        let dream_defaults = crate::dream_rotation::defaults(root, &entities)
            .map_err(|_| RewardError::InvalidProfile)?;
        Ok(Self {
            entities,
            shop_rows: catalog::table(root, "shop")?,
            dream_defaults,
            progression: InitialProgress::load(root).map_err(|_| RewardError::InvalidProfile)?,
            experience: by_level(catalog::table(root, "experience")?)?,
            vip: by_level(catalog::table(root, "vip")?)?,
            souls: catalog::table(root, "soul")?
                .into_iter()
                .map(|r| {
                    Ok((
                        r["classId"].as_i64().ok_or(RewardError::InvalidProfile)?,
                        r["kindId"].as_i64().ok_or(RewardError::InvalidProfile)?,
                    ))
                })
                .collect::<Result<_, RewardError>>()?,
        })
    }
    /// All rewards either succeed together or leave the input unchanged.
    pub fn grant(
        &self,
        player: &mut Value,
        rewards: &[Value],
        now_ms: i64,
    ) -> Result<Value, RewardError> {
        let mut copy = player.clone();
        let mut total = Map::new();
        for reward in rewards {
            if let Some((key, count)) = self.add_one(&mut copy, reward, now_ms)? {
                let old = total.get(&key).and_then(Value::as_i64).unwrap_or(0);
                total.insert(
                    key,
                    json!(old.checked_add(count).ok_or(RewardError::Overflow)?),
                );
            }
        }
        *player = copy;
        Ok(Value::Object(total))
    }
    /// Applies box rewards atomically, including batches of the same hero.
    pub fn grant_box(
        &self,
        player: &mut Value,
        rewards: &[Value],
        now: i64,
    ) -> Result<Value, RewardError> {
        let mut copy = player.clone();
        let mut totals = Map::new();
        for reward in rewards {
            let id = reward["entityId"]
                .as_i64()
                .ok_or(RewardError::InvalidReward)?;
            let row = self.entities.get(id)?;
            let count = reward["count"]
                .as_i64()
                .filter(|n| {
                    *n >= 1
                        && *n
                            <= if row["type"] == "money" {
                                1_000_000_000_000
                            } else {
                                1_000_000
                            }
                })
                .ok_or(RewardError::InvalidReward)?;
            if row["type"] != "role" {
                merge(
                    &mut totals,
                    self.grant(&mut copy, std::slice::from_ref(reward), now)?,
                )?;
                continue;
            }
            let star = reward
                .get("extra")
                .and_then(|v| v.get("star"))
                .map_or(Some(1), Value::as_i64)
                .filter(|n| (1..=20).contains(n))
                .ok_or(RewardError::InvalidReward)?;
            let mut first = reward.clone();
            first["count"] = json!(1);
            let mut out = self.grant(&mut copy, &[first], now)?;
            if let Some(v) = out
                .as_object_mut()
                .ok_or(RewardError::InvalidProfile)?
                .shift_remove(&id.to_string())
            {
                out[format!("{id}_star_{star}")] = v;
            }
            merge(&mut totals, out)?;
            if count > 1 {
                let equivalents = self
                    .entities
                    .constants()
                    .pointer("/server/ROLE/CONSTS/EQUIVALENT_SOULS")
                    .and_then(Value::as_array)
                    .ok_or(RewardError::InvalidProfile)?;
                let n = equivalents
                    .get(star as usize)
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                if n > 0 {
                    let class = row["classId"].as_i64().ok_or(RewardError::InvalidProfile)?;
                    let soul = *self.souls.get(&class).ok_or(RewardError::InvalidProfile)?;
                    let amount = n.checked_mul(count - 1).ok_or(RewardError::Overflow)?;
                    merge(
                        &mut totals,
                        self.grant(
                            &mut copy,
                            &[json!({"entityId":soul,"count":amount,"extra":{}})],
                            now,
                        )?,
                    )?;
                }
            }
        }
        *player = copy;
        Ok(Value::Object(totals))
    }
    fn add_one(
        &self,
        p: &mut Value,
        reward: &Value,
        now: i64,
    ) -> Result<Option<(String, i64)>, RewardError> {
        let id = reward["entityId"]
            .as_i64()
            .ok_or(RewardError::InvalidReward)?;
        let count = reward["count"]
            .as_i64()
            .filter(|n| *n > 0)
            .ok_or(RewardError::InvalidReward)?;
        let extra = reward.get("extra").cloned().unwrap_or_else(|| json!({}));
        let mut key = id.to_string();
        match id {
            100 => self.experience(p, count)?,
            99 => add_field(p, "actionPoint", count)?,
            101 => add_field(p, "coin", count)?,
            102 => add_field(p, "gem", count)?,
            98 => {
                let vip = p
                    .get_mut("vip")
                    .and_then(Value::as_object_mut)
                    .ok_or(RewardError::InvalidProfile)?;
                let top = vip
                    .get("topUpGem")
                    .map_or(Some(0), Value::as_i64)
                    .ok_or(RewardError::InvalidProfile)?
                    .checked_add(count)
                    .ok_or(RewardError::Overflow)?;
                let mut level = vip
                    .get("level")
                    .and_then(Value::as_i64)
                    .ok_or(RewardError::InvalidProfile)?;
                let max = *self.vip.keys().max().ok_or(RewardError::InvalidProfile)?;
                while level < max {
                    let threshold = self
                        .vip
                        .get(&level)
                        .and_then(|v| v["nextLevelTopUpGem"].as_i64())
                        .ok_or(RewardError::InvalidProfile)?;
                    if top < threshold {
                        break;
                    }
                    level += 1;
                }
                vip.insert("level".into(), json!(level));
                vip.insert("topUpGem".into(), json!(top));
                let skill = self
                    .vip
                    .get(&level)
                    .and_then(|v| v["increaseSkillPointMax"].as_i64())
                    .ok_or(RewardError::InvalidProfile)?;
                p.get_mut("timesMaxMap")
                    .and_then(Value::as_object_mut)
                    .ok_or(RewardError::InvalidProfile)?
                    .insert("skillPoint".into(), json!(5 + skill));
            }
            _ => {
                if self.entities.get(id)?["type"] == "role" {
                    if count != 1 {
                        return Err(RewardError::InvalidReward);
                    }
                    let class = self.entities.get(id)?["classId"]
                        .as_i64()
                        .ok_or(RewardError::InvalidProfile)?;
                    let roles = p
                        .pointer("/team/roles")
                        .and_then(Value::as_object)
                        .ok_or(RewardError::InvalidProfile)?;
                    let mut owned = false;
                    for role in roles.values() {
                        let k = role["kindId"].as_i64().ok_or(RewardError::InvalidProfile)?;
                        if self.entities.get(k)?["classId"].as_i64() == Some(class) {
                            owned = true;
                            break;
                        }
                    }
                    if !owned {
                        let star = extra
                            .get("star")
                            .map_or(Some(1), Value::as_i64)
                            .ok_or(RewardError::InvalidReward)?;
                        let mut idx = 0i64;
                        for k in roles.keys() {
                            idx =
                                idx.max(k.parse::<i64>().map_err(|_| RewardError::InvalidProfile)?)
                        }
                        idx = idx.checked_add(1).ok_or(RewardError::Overflow)?;
                        let role = self
                            .progression
                            .create(&self.entities, p, id, idx, star)
                            .map_err(|_| RewardError::InvalidProfile)?;
                        p.pointer_mut("/team/roles")
                            .and_then(Value::as_object_mut)
                            .ok_or(RewardError::InvalidProfile)?
                            .insert(idx.to_string(), role);
                        let roles = p
                            .pointer("/team/roles")
                            .and_then(Value::as_object)
                            .ok_or(RewardError::InvalidProfile)?;
                        let mut power = BigInt::from(0);
                        for role in roles.values() {
                            let v = role.get("power").and_then(Value::as_number).map_or(
                                Ok(BigInt::from(0)),
                                |n| {
                                    BigInt::from_str(&n.to_string())
                                        .map_err(|_| RewardError::InvalidProfile)
                                },
                            )?;
                            power += v;
                        }
                        p["power"] = Value::Number(
                            Number::from_str(&power.to_string())
                                .map_err(|_| RewardError::Overflow)?,
                        );
                        return Ok(Some((key, count)));
                    }
                    let star = extra
                        .get("star")
                        .map_or(Some(1), Value::as_i64)
                        .ok_or(RewardError::InvalidReward)?;
                    let values = self
                        .entities
                        .constants()
                        .pointer("/server/ROLE/CONSTS/EQUIVALENT_SOULS")
                        .and_then(Value::as_array)
                        .ok_or(RewardError::InvalidProfile)?;
                    let amount = if star >= 0 {
                        values
                            .get(star as usize)
                            .and_then(Value::as_i64)
                            .unwrap_or(0)
                    } else {
                        0
                    };
                    if amount == 0 {
                        return Ok(None);
                    }
                    let soul = *self.souls.get(&class).ok_or(RewardError::InvalidProfile)?;
                    return self.add_one(
                        p,
                        &json!({"entityId":soul,"count":amount,"extra":{}}),
                        now,
                    );
                }
                inventory_grant::insert(&self.entities, p, id, count, &extra, now)?;
                if id == 1 || id == 2 {
                    let n = inventory::stack_count(p, 2, now)
                        .map_err(|_| RewardError::InvalidProfile)?;
                    p["topUpPoint"] = Value::Number(
                        Number::from_str(&n.to_string()).map_err(|_| RewardError::Overflow)?,
                    );
                }
                if id == 351 {
                    if let Some(n) = extra
                        .get("id")
                        .and_then(Value::as_i64)
                        .filter(|n| [90000010, 90000020, 90000030].contains(n))
                    {
                        key = format!("351_id_{n}");
                    }
                }
            }
        }
        Ok(Some((key, count)))
    }
    pub(crate) fn experience(&self, p: &mut Value, amount: i64) -> Result<(), RewardError> {
        let mut level = p["level"].as_i64().ok_or(RewardError::InvalidProfile)?;
        let mut exp = p["experience"]
            .as_i64()
            .ok_or(RewardError::InvalidProfile)?
            .checked_add(amount)
            .ok_or(RewardError::Overflow)?;
        while level < 100 {
            let needed = self
                .experience
                .get(&level)
                .and_then(|v| v["playerExp"].as_i64())
                .filter(|v| *v > 0)
                .ok_or(RewardError::InvalidProfile)?;
            if exp < needed {
                break;
            }
            exp -= needed;
            level += 1;
            p.get_mut("timesMaxMap")
                .and_then(Value::as_object_mut)
                .ok_or(RewardError::InvalidProfile)?
                .insert("actionPoint".into(), json!(60 + level));
            add_field(
                p,
                "actionPoint",
                if level <= 7 {
                    20
                } else if level <= 11 {
                    30
                } else if level <= 20 {
                    40
                } else if level <= 30 {
                    60
                } else if level <= 40 {
                    80
                } else if level <= 50 {
                    100
                } else {
                    120
                },
            )?;
        }
        p["experience"] = json!(exp);
        p["level"] = json!(level);
        p["nextLevelExp"] = self
            .experience
            .get(&level)
            .and_then(|v| v.get("playerExp"))
            .ok_or(RewardError::InvalidProfile)?
            .clone();
        Ok(())
    }
}
fn add_field(p: &mut Value, key: &str, amount: i64) -> Result<(), RewardError> {
    let old = p
        .get(key)
        .and_then(Value::as_number)
        .ok_or(RewardError::InvalidProfile)?;
    let next = BigInt::from_str(&old.to_string()).map_err(|_| RewardError::InvalidProfile)?
        + BigInt::from(amount);
    p[key] = Value::Number(Number::from_str(&next.to_string()).map_err(|_| RewardError::Overflow)?);
    Ok(())
}

fn merge(out: &mut Map<String, Value>, source: Value) -> Result<(), RewardError> {
    for (key, value) in source.as_object().ok_or(RewardError::InvalidProfile)? {
        let v = value.as_i64().ok_or(RewardError::InvalidProfile)?;
        let old = out.get(key).and_then(Value::as_i64).unwrap_or(0);
        out.insert(
            key.clone(),
            json!(old.checked_add(v).ok_or(RewardError::Overflow)?),
        );
    }
    Ok(())
}
