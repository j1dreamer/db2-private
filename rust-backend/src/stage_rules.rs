//! Validation of adventure map access and challenge limits.
use crate::{catalog, inventory_grant::Entities};
use chrono::{Datelike, TimeZone, Utc};
use serde_json::Value;
use std::{collections::HashMap, path::Path};
#[derive(Debug)]
pub enum StageError {
    Invalid,
    Data,
}
pub struct StageRules {
    big: HashMap<i64, Value>,
    small: HashMap<i64, Value>,
    previous: HashMap<i64, (i64, i64)>,
    normal_end: HashMap<i64, (i64, i64)>,
    vip: HashMap<i64, Value>,
}
fn n(v: &Value, k: &str) -> Result<i64, StageError> {
    v[k].as_i64().ok_or(StageError::Data)
}
fn num(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_i64).unwrap_or(0)
}
pub(crate) fn stars(p: &Value, typ: i64, bid: i64, sid: i64) -> i64 {
    p["smapStarMap"][typ.to_string()][bid.to_string()][sid.to_string()]
        .as_i64()
        .unwrap_or(0)
}
impl StageRules {
    pub fn load(root: &Path) -> Result<Self, StageError> {
        let big: HashMap<i64, Value> = catalog::table(root, "bmap")
            .map_err(|_| StageError::Data)?
            .into_iter()
            .filter(|r| r["type"].as_i64().is_some_and(|v| (1..=6).contains(&v)))
            .map(|r| Ok((n(&r, "kindId")?, r)))
            .collect::<Result<_, StageError>>()?;
        let mut ordered: Vec<Value> = catalog::table(root, "smap")
            .map_err(|_| StageError::Data)?
            .into_iter()
            .filter(|s| s["bmapId"].as_i64().is_some_and(|b| big.contains_key(&b)))
            .collect();
        ordered.sort_by_key(|r| {
            let b = &big[&r["bmapId"].as_i64().unwrap()];
            (num(b, "type"), num(b, "rankId"), num(r, "rankId"))
        });
        let mut previous = HashMap::new();
        let mut last = HashMap::new();
        let mut normal_end = HashMap::new();
        for row in &ordered {
            let sid = n(row, "kindId")?;
            let bid = n(row, "bmapId")?;
            let b = &big[&bid];
            let typ = n(b, "type")?;
            if let Some(prev) = last.insert(typ, (bid, sid)) {
                previous.insert(sid, prev);
            }
            if typ == 1 {
                normal_end.insert(n(b, "rankId")?, (bid, sid));
            }
        }
        let small = ordered
            .into_iter()
            .map(|r| Ok((n(&r, "kindId")?, r)))
            .collect::<Result<_, StageError>>()?;
        let vip = catalog::table(root, "vip")
            .map_err(|_| StageError::Data)?
            .into_iter()
            .map(|r| Ok((n(&r, "level")?, r)))
            .collect::<Result<_, StageError>>()?;
        Ok(Self {
            big,
            small,
            previous,
            normal_end,
            vip,
        })
    }
    pub fn maps(&self, sid: i64) -> Result<(&Value, &Value), StageError> {
        let s = self.small.get(&sid).ok_or(StageError::Invalid)?;
        let b = self.big.get(&n(s, "bmapId")?).ok_or(StageError::Data)?;
        Ok((b, s))
    }
    pub fn check(&self, e: &Entities, p: &Value, sid: i64, now: i64) -> Result<(), StageError> {
        if sid < 1 || sid > 1_000_000_000 {
            return Err(StageError::Invalid);
        }
        let (b, s) = self.maps(sid)?;
        let typ = n(b, "type")?;
        let bid = n(b, "kindId")?;
        let level = n(p, "level")?;
        if level < num(b, "levelLimit").max(num(s, "levelLimit")) {
            return Err(StageError::Invalid);
        }
        let key = match typ {
            3 => Some("MAP_TYPE_3"),
            4 => Some("MAP_TYPE_4"),
            5 => Some("SIX"),
            6 => Some("MAP_TYPE_6"),
            _ => None,
        };
        if let Some(k) = key {
            if level < n(&e.constants()["client"]["CONSTS"]["UNLOCK_LEVEL"], k)? {
                return Err(StageError::Invalid);
            }
        }
        let days = &e.constants()["server"]["MAP"]["CONSTS"]["MAP_OPEN_DAYS_MAP"][bid.to_string()];
        if !days.is_null() {
            let local = Utc
                .timestamp_millis_opt(now)
                .single()
                .ok_or(StageError::Data)?
                + chrono::Duration::hours(7);
            let day = local.weekday().num_days_from_sunday() as i64;
            if !days
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v.as_i64() == Some(day)))
            {
                return Err(StageError::Invalid);
            }
        }
        if [1, 2, 6].contains(&typ) {
            if let Some((pb, ps)) = self.previous.get(&sid) {
                if stars(p, typ, *pb, *ps) == 0 {
                    return Err(StageError::Invalid);
                }
            }
        }
        if typ == 2 {
            let rank = n(b, "rankId")?;
            let (nb, ns) = self.normal_end.get(&rank).ok_or(StageError::Invalid)?;
            if stars(p, 1, *nb, *ns) == 0 {
                return Err(StageError::Invalid);
            }
        }
        let repeat = s["repeatable"].as_bool().unwrap_or(false) || num(s, "repeatable") != 0;
        if !repeat && stars(p, typ, bid, sid) != 0 {
            return Err(StageError::Invalid);
        }
        Ok(())
    }
    pub fn limit(&self, p: &Value, sid: i64) -> Result<(Option<i64>, i64), StageError> {
        let (b, s) = self.maps(sid)?;
        let typ = n(b, "type")?;
        let bid = n(b, "kindId")?;
        let counters = &p["smapTimesMap"][typ.to_string()];
        if typ == 1 || typ == 2 {
            return Ok((
                s["times"].as_i64(),
                counters[bid.to_string()][sid.to_string()]
                    .as_i64()
                    .unwrap_or(0),
            ));
        }
        let player_vip = &p["vip"];
        let vip = self
            .vip
            .get(&n(player_vip, "level")?)
            .ok_or(StageError::Data)?;
        let maximum = num(b, "times")
            + num(vip, &format!("increaseMapType{typ}Times"))
            + num(player_vip, &format!("buyMapType{typ}Times"));
        let mut used = 0i64;
        if typ == 5 || typ == 6 {
            if let Some(chapters) = counters.as_object() {
                for chapter in chapters.values() {
                    if let Some(v) = chapter.as_object() {
                        used += v.values().filter_map(Value::as_i64).sum::<i64>();
                    }
                }
            }
        } else if let Some(v) = counters[bid.to_string()].as_object() {
            used = v.values().filter_map(Value::as_i64).sum();
        }
        Ok((Some(maximum), used))
    }
}
