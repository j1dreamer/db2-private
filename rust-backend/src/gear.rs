//! Equip and unequip hero gear while preserving item instances.
use crate::{
    inventory_grant::Entities,
    rewards::Rewards,
    role_evolution::put_item,
    role_recalc::{learn_skills, Recalculator},
};
use serde_json::{json, Map, Value};
use std::path::Path;
#[derive(Debug)]
pub enum GearError {
    Invalid,
    Locked,
    NoChange,
    Data,
}
pub struct Gear {
    calc: Recalculator,
}
impl Gear {
    pub fn load(root: &Path) -> Result<Self, GearError> {
        Ok(Self {
            calc: Recalculator::load(root).map_err(|_| GearError::Data)?,
        })
    }
    pub fn apply(
        &self,
        rewards: &Rewards,
        player: &mut Value,
        action: &str,
        args: &Map<String, Value>,
        now: i64,
    ) -> Result<(), GearError> {
        let typ = ["Stone", "Artifact", "Capsule", "StarSign"]
            .into_iter()
            .find(|t| action.ends_with(t))
            .ok_or(GearError::Invalid)?;
        if !["equip", "equipAll", "unEquip", "unEquipAll"]
            .iter()
            .any(|prefix| action == format!("{prefix}{typ}"))
        {
            return Err(GearError::Invalid);
        }
        let idx = index(args.get("teamIndex").ok_or(GearError::Invalid)?)?.to_string();
        let mut p = player.clone();
        let mut role = p
            .pointer("/team/roles")
            .and_then(|v| v.get(&idx))
            .cloned()
            .ok_or(GearError::Invalid)?;
        let unlock_key = match typ {
            "StarSign" => "STAR_SIGN",
            "Stone" => "STONE",
            "Artifact" => "ARTIFACT",
            "Capsule" => "CAPSULE",
            _ => return Err(GearError::Invalid),
        };
        let minimum = rewards
            .entities
            .constants()
            .pointer("/client/CONSTS/UNLOCK_LEVEL")
            .and_then(|v| v.get(unlock_key))
            .and_then(Value::as_i64)
            .ok_or(GearError::Data)?;
        if num(&p, "level")? < minimum {
            return Err(GearError::Locked);
        }
        let cfg = rewards
            .entities
            .constants()
            .pointer("/server/EQUIPMENTS/CONSTS")
            .ok_or(GearError::Data)?;
        let slot_key = match typ {
            "Stone" => "STONE_ITEM_TYPES",
            "Artifact" => "ARTIFACT_ITEM_TYPES",
            "Capsule" => "CAPSULE_ITEM_TYPES",
            _ => "STAR_SIGN_ITEM_TYPES",
        };
        let need = cfg["EQUIP_TYPE_NEED_AWAKE_LEVEL_MAP"]
            .as_object()
            .ok_or(GearError::Data)?;
        let awake = num(&role, "awakeLevel")?;
        let slots: Vec<String> = cfg[slot_key]
            .as_array()
            .ok_or(GearError::Data)?
            .iter()
            .filter_map(|v| v.as_str())
            .filter(|k| awake >= need.get(*k).and_then(Value::as_i64).unwrap_or(0))
            .map(str::to_string)
            .collect();
        let basis = num(&role, "idx")?.to_string();
        if p.get("privateRoleBases").is_none() {
            p["privateRoleBases"] = json!({})
        }
        if p.get("privateRoleInvestments").is_none() {
            p["privateRoleInvestments"] = json!({})
        }
        if p["privateRoleBases"].get(&basis).is_none() {
            let mut base = role.clone();
            base["equipments"]
                .as_object_mut()
                .ok_or(GearError::Data)?
                .retain(|k, _| k.starts_with("evlItem_"));
            p["privateRoleBases"][&basis] = base;
        }
        if p["privateRoleInvestments"].get(&basis).is_none() {
            p["privateRoleInvestments"][&basis] = json!([])
        }
        let mut changed = false;
        let valid = match typ {
            "Stone" => "stone",
            "Artifact" => "artifact",
            "Capsule" => "capsule",
            _ => "starSign",
        };
        if action.starts_with("unEquip") {
            let targets = if action.starts_with("unEquipAll") {
                slots.clone()
            } else {
                vec![args
                    .get("equipmentType")
                    .and_then(Value::as_str)
                    .ok_or(GearError::Invalid)?
                    .to_string()]
            };
            if targets.iter().any(|s| !slots.contains(s)) {
                return Err(GearError::Invalid);
            }
            for slot in targets {
                let old = role["equipments"]
                    .get(&slot)
                    .filter(|v| v.as_object().is_some_and(|m| !m.is_empty()))
                    .cloned();
                if let Some(old) = old {
                    put_item(rewards, &mut p, &old, now).map_err(|_| GearError::Data)?;
                    role["equipments"][&slot] = Value::Null;
                    changed = true;
                }
            }
        } else if action.starts_with("equipAll") {
            for slot in &slots {
                let current = role["equipments"]
                    .get(slot)
                    .filter(|v| v.as_object().is_some_and(|m| !m.is_empty()))
                    .cloned();
                let current_score = current
                    .as_ref()
                    .map(|v| score(&rewards.entities, v))
                    .transpose()?;
                let mut best: Option<(Vec<i64>, Value)> = None;
                for item in p["bag"]["items"]
                    .as_object()
                    .ok_or(GearError::Data)?
                    .values()
                {
                    let expiry = item["expireTime"].as_i64().unwrap_or(0);
                    if expiry != 0 && expiry < now {
                        continue;
                    }
                    let row = rewards
                        .entities
                        .get(num(item, "kindId")?)
                        .map_err(|_| GearError::Data)?;
                    if row["type"] != valid
                        || !compatible(&rewards.entities, &role, item, typ, slot)?
                    {
                        continue;
                    }
                    let rank = score(&rewards.entities, item)?;
                    if current_score.as_ref().is_some_and(|v| rank <= *v) {
                        continue;
                    }
                    if best.as_ref().is_none_or(|(v, _)| rank > *v) {
                        best = Some((rank, item.clone()));
                    }
                }
                if let Some((_, item)) = best {
                    equip_at(rewards, &mut p, &mut role, &item, slot, now)?;
                    changed = true;
                }
            }
        } else {
            let i = index(args.get("bagIndex").ok_or(GearError::Invalid)?)?;
            let item = p["bag"]["items"]
                .get(i.to_string())
                .cloned()
                .ok_or(GearError::Invalid)?;
            let expiry = item["expireTime"].as_i64().unwrap_or(0);
            if expiry != 0 && expiry < now {
                return Err(GearError::Invalid);
            }
            let row = rewards
                .entities
                .get(num(&item, "kindId")?)
                .map_err(|_| GearError::Invalid)?;
            if row["type"] != valid {
                return Err(GearError::Invalid);
            }
            let mut choices = Vec::new();
            for slot in &slots {
                if compatible(&rewards.entities, &role, &item, typ, slot)? {
                    let current = role["equipments"]
                        .get(slot)
                        .filter(|v| v.as_object().is_some_and(|m| !m.is_empty()));
                    let rank = if let Some(c) = current {
                        score(&rewards.entities, c)?
                    } else {
                        vec![]
                    };
                    choices.push((current.is_some(), rank, slot.clone()));
                }
            }
            let slot = choices
                .into_iter()
                .min_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)))
                .ok_or(GearError::Invalid)?
                .2;
            equip_at(rewards, &mut p, &mut role, &item, &slot, now)?;
            changed = true;
        }
        if !changed {
            return Err(GearError::NoChange);
        }
        learn_skills(&rewards.entities, &mut role).map_err(|_| GearError::Data)?;
        p["team"]["roles"][&idx] = role;
        self.calc
            .friendships(&rewards.entities, &mut p)
            .map_err(|_| GearError::Data)?;
        *player = p;
        Ok(())
    }
}
fn compatible(
    entities: &Entities,
    role: &Value,
    item: &Value,
    typ: &str,
    slot: &str,
) -> Result<bool, GearError> {
    let row = entities
        .get(num(item, "kindId")?)
        .map_err(|_| GearError::Data)?;
    if typ == "Stone" {
        return Ok(row["equipmentType"].as_str() == Some(slot));
    }
    if typ == "Artifact" {
        for (k, v) in role["equipments"].as_object().ok_or(GearError::Data)? {
            if k != slot && v.is_object() && v["kindId"] == item["kindId"] {
                return Ok(false);
            }
        }
    }
    Ok(true)
}
fn score(entities: &Entities, item: &Value) -> Result<Vec<i64>, GearError> {
    let kind = num(item, "kindId")?;
    let row = entities.get(kind).map_err(|_| GearError::Data)?;
    let mut total = 0;
    if let Some(skills) = item["skillInfo"].as_object() {
        for skill in skills.values() {
            total += num(skill, "level")?;
        }
    }
    Ok(vec![
        num(row, "color")?,
        item["star"].as_i64().unwrap_or(0),
        item["level"].as_i64().unwrap_or(0),
        total,
        kind,
    ])
}
fn equip_at(
    rewards: &Rewards,
    p: &mut Value,
    role: &mut Value,
    item: &Value,
    slot: &str,
    now: i64,
) -> Result<(), GearError> {
    let old = role["equipments"]
        .get(slot)
        .filter(|v| v.as_object().is_some_and(|m| !m.is_empty()))
        .cloned();
    let mut val = item.clone();
    val.as_object_mut()
        .ok_or(GearError::Data)?
        .shift_remove("idx");
    val["count"] = json!(1);
    let index = num(item, "idx")?;
    let items = p["bag"]["items"].as_object_mut().ok_or(GearError::Data)?;
    let existing = items
        .get_mut(&index.to_string())
        .ok_or(GearError::Invalid)?;
    let left = num(existing, "count")? - 1;
    if left < 0 {
        return Err(GearError::Invalid);
    }
    if left == 0 {
        items.shift_remove(&index.to_string());
    } else {
        existing["count"] = json!(left)
    }
    role["equipments"][slot] = val;
    if let Some(old) = old {
        put_item(rewards, p, &old, now).map_err(|_| GearError::Data)?
    }
    Ok(())
}
fn num(v: &Value, k: &str) -> Result<i64, GearError> {
    v[k].as_i64().ok_or(GearError::Data)
}
fn index(v: &Value) -> Result<i64, GearError> {
    match v {
        Value::Number(n) => n.as_i64(),
        Value::String(s) if !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()) => {
            s.parse().ok()
        }
        _ => None,
    }
    .filter(|n| *n >= 0)
    .ok_or(GearError::Invalid)
}
