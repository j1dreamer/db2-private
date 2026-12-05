//! Inventory insertion, including original capsule and star-sign randomization.
use crate::catalog::{self, CatalogError};
use rand::Rng;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

#[derive(Debug)]
pub enum GrantError {
    Catalog(CatalogError),
    MissingEntity,
    InvalidProfile,
    InvalidAmount,
    InvalidExtra,
}
impl From<CatalogError> for GrantError {
    fn from(e: CatalogError) -> Self {
        Self::Catalog(e)
    }
}
pub struct Entities {
    rows: HashMap<i64, Value>,
    ship_exp: Value,
    constants: Value,
}
impl Entities {
    pub fn load(root: &Path) -> Result<Self, GrantError> {
        let mut rows = HashMap::new();
        for name in ["entity", "entityExt"] {
            for row in catalog::table(root, name)? {
                let id = row["kindId"].as_i64().ok_or(GrantError::InvalidProfile)?;
                rows.insert(id, row);
            }
        }
        let mut kinds: Vec<String> = rows
            .values()
            .map(|r| {
                r["type"]
                    .as_str()
                    .map(str::to_owned)
                    .ok_or(GrantError::InvalidProfile)
            })
            .collect::<Result<HashSet<_>, _>>()?
            .into_iter()
            .collect();
        kinds.sort();
        for kind in kinds {
            let sub = match catalog::table(root, &kind) {
                Ok(v) => v,
                Err(CatalogError::Io(e)) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e.into()),
            };
            for row in sub {
                let id = row["kindId"].as_i64().ok_or(GrantError::InvalidProfile)?;
                if let Some(base) = rows.get_mut(&id) {
                    base.as_object_mut()
                        .ok_or(GrantError::InvalidProfile)?
                        .extend(row.as_object().ok_or(GrantError::InvalidProfile)?.clone());
                }
            }
        }
        let ship_exp = catalog::table(root, "experience")?
            .into_iter()
            .find(|r| r["level"] == 1)
            .and_then(|r| r.get("shipExp").cloned())
            .ok_or(GrantError::InvalidProfile)?;
        let mut constants: Value = serde_json::from_slice(
            &std::fs::read(root.join("clientConstants.json")).map_err(CatalogError::Io)?,
        )
        .map_err(CatalogError::Json)?;
        let rules: Value = serde_json::from_slice(
            &std::fs::read(root.join("clientRules.json")).map_err(CatalogError::Io)?,
        )
        .map_err(CatalogError::Json)?;
        for (dotted, value) in rules["config"]
            .as_object()
            .ok_or(GrantError::InvalidProfile)?
        {
            let mut target = constants
                .get_mut("server")
                .ok_or(GrantError::InvalidProfile)?;
            let parts: Vec<_> = dotted.split('.').collect();
            for part in &parts[..parts.len() - 1] {
                target = target.get_mut(*part).ok_or(GrantError::InvalidProfile)?;
            }
            target
                .as_object_mut()
                .ok_or(GrantError::InvalidProfile)?
                .insert(parts[parts.len() - 1].to_owned(), value.clone());
        }
        Ok(Self {
            rows,
            ship_exp,
            constants,
        })
    }
    pub fn get(&self, kind: i64) -> Result<&Value, GrantError> {
        self.rows.get(&kind).ok_or(GrantError::MissingEntity)
    }
    pub fn iter(&self) -> impl Iterator<Item = (&i64, &Value)> {
        self.rows.iter()
    }
    pub fn constants(&self) -> &Value {
        &self.constants
    }
}
pub(crate) fn ship_attrs(item: &mut Value, row: &Value) -> Result<(), GrantError> {
    let star = item["star"].as_i64().ok_or(GrantError::InvalidProfile)?;
    let level = item["level"].as_i64().ok_or(GrantError::InvalidProfile)?;
    let skill = item["skillLevel"]
        .as_i64()
        .ok_or(GrantError::InvalidProfile)?;
    let growth = row["growth"].as_f64().ok_or(GrantError::InvalidProfile)?;
    let value = ((100 * (star - 1) + level) as f64) * growth;
    let mut attrs = json!({"hp":0,"atk":0,"def":0,"mdef":0});
    let keys: &[&str] = match row["attrType"].as_i64() {
        Some(1) => &["hp"],
        Some(2) => &["atk"],
        Some(3) => &["def", "mdef"],
        _ => return Err(GrantError::InvalidProfile),
    };
    for key in keys {
        attrs[*key] = json!(value)
    }
    let power = (0.1 * attrs["hp"].as_f64().unwrap()
        + attrs["atk"].as_f64().unwrap()
        + attrs["def"].as_f64().unwrap()
        + attrs["mdef"].as_f64().unwrap()
        + 30.0 * skill as f64)
        .round_ties_even();
    item["attr"] = attrs;
    item["power"] = json!(power as i64);
    Ok(())
}
pub(crate) fn model(
    entities: &Entities,
    kind: i64,
    extra: &Value,
    below: &mut impl FnMut(u64) -> u64,
) -> Result<Value, GrantError> {
    let row = entities.get(kind)?;
    let typ = row["type"].as_str().ok_or(GrantError::InvalidProfile)?;
    let obj = extra.as_object().ok_or(GrantError::InvalidExtra)?;
    let mut item = json!({"kindId":kind,"count":1});
    if kind == 351 {
        let default = json!({"kindName":"Private reward box","desc":"Private server reward: 1,000 coin.","imgId":351,"color":7,"dropListDesc":"101x1000"});
        let cfg = obj
            .get("privateBoxConfig")
            .filter(|v| !v.is_null() && !v.as_object().is_some_and(|o| o.is_empty()))
            .unwrap_or(&default);
        let c = cfg.as_object().ok_or(GrantError::InvalidExtra)?;
        if ["kindName", "desc", "imgId", "color"]
            .iter()
            .any(|k| !c.contains_key(*k))
            || !["dropListDesc", "rdDropListDesc"].iter().any(|k| {
                c.get(*k)
                    .and_then(Value::as_str)
                    .is_some_and(|v| !v.is_empty())
            })
        {
            return Err(GrantError::InvalidExtra);
        }
        for key in [
            "kindName",
            "desc",
            "imgId",
            "color",
            "dropListDesc",
            "rdDropListDesc",
            "selectCount",
        ] {
            if let Some(v) = c.get(key) {
                item[key] = v.clone();
            }
        }
    } else if typ == "artifact" || typ == "fruit" {
        item["star"] = json!(1);
        item["increaseTimes"] = json!(0);
    } else if typ == "ship" {
        for (k, v) in [
            ("level", json!(1)),
            ("star", json!(1)),
            ("skillLevel", json!(1)),
            ("experience", json!(0)),
            ("nextLevelExp", entities.ship_exp.clone()),
        ] {
            item[k] = v;
        }
        ship_attrs(&mut item, row)?;
    } else if typ == "capsule" {
        let cfg = entities
            .constants
            .pointer("/server/CAPSULE/CONSTS/ATTR_VALUES_MAP")
            .and_then(Value::as_object)
            .ok_or(GrantError::InvalidProfile)?;
        let excluded = [
            "incHpRate",
            "unDeBuffRate",
            "beginMaxHpRateShield",
            "beginHitDmgRate",
            "beginHitMdmgRate",
            "hitUnReviveRate",
            "hitRateSilence2",
            "hitRepeledRate2",
            "hitBleedingHpRate",
            "recoverHp10SecRate2",
            "beginRecoverFullMpRate",
            "removeDeBuffSec",
            "reboundDmgRate",
        ];
        let mut keys: Vec<_> = cfg
            .keys()
            .filter(|k| kind != 60001 || !excluded.contains(&k.as_str()))
            .cloned()
            .collect();
        let count = row["extra"]["buildCount"]
            .as_u64()
            .ok_or(GrantError::InvalidProfile)?;
        let weights = row["extra"]["levelWeightMap"]
            .as_object()
            .ok_or(GrantError::InvalidProfile)?;
        let total = weights
            .values()
            .try_fold(0u64, |sum, v| sum.checked_add(v.as_u64()?))
            .ok_or(GrantError::InvalidProfile)?;
        if total == 0 || count as usize > keys.len() {
            return Err(GrantError::InvalidProfile);
        }
        let mut skills = serde_json::Map::new();
        for _ in 0..count {
            let draw = below(keys.len() as u64);
            if draw >= keys.len() as u64 {
                return Err(GrantError::InvalidProfile);
            }
            let key = keys.remove(draw as usize);
            let mut n = below(total);
            if n >= total {
                return Err(GrantError::InvalidProfile);
            }
            let mut level = None;
            for (k, v) in weights {
                let w = v.as_u64().ok_or(GrantError::InvalidProfile)?;
                if n < w {
                    level = Some(k.parse::<i64>().map_err(|_| GrantError::InvalidProfile)?);
                    break;
                }
                n -= w;
            }
            skills.insert(
                key,
                json!({"level":level.ok_or(GrantError::InvalidProfile)?}),
            );
        }
        item["skillInfo"] = Value::Object(skills);
        item["cacheSkillInfo"] = json!({});
    } else if typ == "starSign" {
        let attr = row["extra"]["attr"]
            .as_str()
            .ok_or(GrantError::InvalidProfile)?;
        let color = row["extra"]["color"]
            .as_u64()
            .filter(|c| *c > 0)
            .ok_or(GrantError::InvalidProfile)?;
        let range = entities
            .constants
            .pointer("/server/STAR_SIGN/CONSTS/COLOR_ATTR_VALUE_RANGE_MAP")
            .and_then(|v| v.get(attr))
            .and_then(|v| v.get((color - 1) as usize))
            .and_then(Value::as_array)
            .ok_or(GrantError::InvalidProfile)?;
        let low = range
            .first()
            .and_then(Value::as_i64)
            .ok_or(GrantError::InvalidProfile)?;
        let high = range
            .get(1)
            .and_then(Value::as_i64)
            .filter(|n| *n >= low)
            .ok_or(GrantError::InvalidProfile)?;
        let width = (high - low + 1) as u64;
        let draw = below(width);
        if draw >= width {
            return Err(GrantError::InvalidProfile);
        }
        item["level"] = json!(1);
        item["attrValue"] = json!((low + draw as i64) as f64 / 1000.0);
    }
    if let Some(star) = obj.get("star") {
        let n = star
            .as_i64()
            .filter(|n| (1..=10).contains(n))
            .ok_or(GrantError::InvalidExtra)?;
        if !["artifact", "fruit", "ship"].contains(&typ) {
            return Err(GrantError::InvalidExtra);
        }
        item["star"] = json!(n);
        if typ == "ship" {
            ship_attrs(&mut item, row)?;
        }
    }
    if let Some(expires) = obj.get("expireTime") {
        if expires.as_i64().filter(|v| *v > 0).is_none() {
            return Err(GrantError::InvalidExtra);
        }
        item["expireTime"] = expires.clone();
    }
    Ok(item)
}
/// Equivalent of voucher_expiry for UTC+7; clock is an injected Unix timestamp in ms.
pub fn voucher_expiry(player: &Value, now_ms: i64) -> Result<i64, GrantError> {
    let minute = player
        .get("privateVoucherExpiryMinute")
        .map_or(Some(1439), Value::as_i64)
        .filter(|n| (0..1440).contains(n))
        .ok_or(GrantError::InvalidProfile)?;
    let day = (now_ms + 7 * 3600_000).div_euclid(86_400_000);
    let end = day
        .checked_mul(86_400_000)
        .and_then(|n| n.checked_add(minute * 60_000 + 59_999 - 7 * 3600_000))
        .ok_or(GrantError::InvalidProfile)?;
    Ok(if end <= now_ms {
        end.checked_add(86_400_000)
            .ok_or(GrantError::InvalidProfile)?
    } else {
        end
    })
}
/// Insert on a clone so that errors never partially mutate an in-memory profile.
pub fn insert(
    entities: &Entities,
    player: &mut Value,
    kind: i64,
    count: i64,
    extra: &Value,
    now_ms: i64,
) -> Result<(), GrantError> {
    let mut rng = rand::rngs::OsRng;
    insert_with_random(entities, player, kind, count, extra, now_ms, &mut |upper| {
        rng.gen_range(0..upper)
    })
}
/// Injected randomness for differential testing. Production must call `insert`.
#[doc(hidden)]
pub fn insert_with_random(
    entities: &Entities,
    player: &mut Value,
    kind: i64,
    count: i64,
    extra: &Value,
    now_ms: i64,
    below: &mut impl FnMut(u64) -> u64,
) -> Result<(), GrantError> {
    if !(0..=1_000_000_000_000).contains(&count) {
        return Err(GrantError::InvalidAmount);
    }
    let row = entities.get(kind)?;
    let limit = row
        .get("maxNum")
        .map_or(Some(-1), Value::as_i64)
        .ok_or(GrantError::InvalidProfile)?;
    if limit == 0 || limit == 1 && count > 1000 {
        return Err(GrantError::InvalidAmount);
    }
    let mut extra = extra.as_object().cloned().ok_or(GrantError::InvalidExtra)?;
    if kind == 1
        && !extra
            .get("expireTime")
            .and_then(Value::as_i64)
            .is_some_and(|n| n != 0)
    {
        extra.insert("expireTime".into(), json!(voucher_expiry(player, now_ms)?));
    }
    if kind == 351 {
        if let Some(id) = extra.get("id") {
            let key = if let Some(s) = id.as_str() {
                s.to_owned()
            } else {
                id.to_string()
            };
            let cfg = player
                .get("shop")
                .and_then(|s| s.get("randomBoxList"))
                .and_then(|v| v.get(&key))
                .filter(|v| !v.is_null() && !v.as_object().is_some_and(|m| m.is_empty()))
                .ok_or(GrantError::InvalidExtra)?
                .clone();
            extra.insert("privateBoxConfig".into(), cfg);
        }
    }
    let extra = Value::Object(extra);
    let box_model = if kind == 351 {
        Some(model(entities, kind, &extra, below)?)
    } else {
        None
    };
    let mut candidate = player.clone();
    let bag = candidate
        .get_mut("bag")
        .and_then(Value::as_object_mut)
        .ok_or(GrantError::InvalidProfile)?;
    let mut last = bag
        .get("lastIdx")
        .and_then(Value::as_i64)
        .ok_or(GrantError::InvalidProfile)?;
    let items = bag
        .get_mut("items")
        .and_then(Value::as_object_mut)
        .ok_or(GrantError::InvalidProfile)?;
    let mut left = count;
    while left > 0 {
        let box_fields = [
            "kindName",
            "desc",
            "imgId",
            "color",
            "dropListDesc",
            "rdDropListDesc",
            "selectCount",
        ];
        let found = items.iter().find_map(|(key, item)| {
            let expires = item.get("expireTime").filter(|x| !x.is_null());
            let wanted = extra.get("expireTime").filter(|x| !x.is_null());
            let active =
                expires.map_or(true, |e| e.as_i64().is_some_and(|n| n == 0 || n >= now_ms));
            let amount = item.get("count").and_then(Value::as_i64)?;
            if item["kindId"].as_i64() == Some(kind)
                && active
                && expires == wanted
                && (kind != 351
                    || box_fields.iter().all(|field| {
                        item.get(field) == box_model.as_ref().and_then(|v| v.get(field))
                    }))
                && (limit < 0 || amount < limit)
            {
                Some((key.clone(), amount))
            } else {
                None
            }
        });
        if let Some((key, amount)) = found {
            let add = if limit < 0 {
                left
            } else {
                left.min(limit - amount)
            };
            items.get_mut(&key).unwrap()["count"] = json!(amount + add);
            left -= add;
        } else {
            let add = if limit < 0 { left } else { left.min(limit) };
            left -= add;
            for key in items.keys() {
                last = last.max(key.parse::<i64>().map_err(|_| GrantError::InvalidProfile)?);
            }
            last = last.checked_add(1).ok_or(GrantError::InvalidProfile)?;
            let mut item = model(entities, kind, &extra, below)?;
            item["count"] = json!(add);
            item["idx"] = json!(last);
            items.insert(last.to_string(), item);
        }
    }
    bag.insert("lastIdx".into(), json!(last));
    *player = candidate;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn entities() -> Entities {
        Entities {
            rows: [
                (124, json!({"kindId":124,"type":"money","maxNum":-1})),
                (351, json!({"kindId":351,"type":"box","maxNum":1})),
                (60001, json!({"kindId":60001,"type":"capsule","maxNum":1})),
            ]
            .into_iter()
            .collect(),
            ship_exp: json!(42),
            constants: json!({}),
        }
    }
    #[test]
    fn stacks_and_keeps_distinct_box_configuration() {
        let e = entities();
        let mut p = json!({"bag":{"lastIdx":2,"items":{"2":{"idx":2,"kindId":124,"count":3}}},"shop":{"randomBoxList":{"7":{"kindName":"R","desc":"D","imgId":4,"color":7,"dropListDesc":"101x1"}}}});
        insert(&e, &mut p, 124, 4, &json!({}), 100).unwrap();
        assert_eq!(p["bag"]["items"]["2"]["count"], 7);
        insert(&e, &mut p, 351, 2, &json!({"id":7}), 100).unwrap();
        assert_eq!(p["bag"]["items"]["3"]["kindName"], "R");
        assert_eq!(p["bag"]["items"]["4"]["count"], 1);
        let before = p.clone();
        assert!(insert(&e, &mut p, 351, 1, &json!({"id":8}), 100).is_err());
        assert_eq!(p, before);
        assert!(insert(&e, &mut p, 60001, 1, &json!({}), 100).is_err());
        assert_eq!(p, before);
    }
    #[test]
    fn voucher_expires_at_next_local_cutoff() {
        let p = json!({});
        assert_eq!(voucher_expiry(&p, 0).unwrap(), 61_199_999);
        assert_eq!(voucher_expiry(&p, 61_199_999).unwrap(), 147_599_999);
    }
}
