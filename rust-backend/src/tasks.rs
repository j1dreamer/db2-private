//! Task metrics and task-chain refresh. Claims/rewards are not yet ported.
use crate::{catalog, inventory_grant::Entities};
use chrono::{TimeZone, Timelike, Utc};
use serde_json::{json, Map, Value};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};
#[derive(Debug)]
pub enum TaskError {
    InvalidData,
}
pub struct Tasks {
    rows: Vec<Value>,
}
impl Tasks {
    pub fn load(root: &Path) -> Result<Self, TaskError> {
        Ok(Self {
            rows: catalog::table(root, "task").map_err(|_| TaskError::InvalidData)?,
        })
    }
    /// Reads persisted counters and claims in the caller's transaction.
    pub fn refresh_from_db(
        &self,
        tx: &rusqlite::Transaction<'_>,
        entities: &Entities,
        player: &mut Value,
        now: i64,
    ) -> Result<bool, TaskError> {
        let pid = player["id"].as_i64().ok_or(TaskError::InvalidData)?;
        let day = player["privateDay"]
            .as_str()
            .ok_or(TaskError::InvalidData)?;
        let mut counters = HashMap::new();
        {
            let mut q = tx
                .prepare(
                    "SELECT name,value FROM task_counters WHERE player=?1 AND period IN (?2,'*')",
                )
                .map_err(|_| TaskError::InvalidData)?;
            let rows = q
                .query_map(rusqlite::params![pid, day], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
                })
                .map_err(|_| TaskError::InvalidData)?;
            for row in rows {
                let (k, v) = row.map_err(|_| TaskError::InvalidData)?;
                counters.insert(k, v);
            }
        }
        let mut claims = HashSet::new();
        {
            let mut q = tx
                .prepare(
                    "SELECT task,period FROM task_claims WHERE player=?1 AND period IN (?2,'*')",
                )
                .map_err(|_| TaskError::InvalidData)?;
            let rows = q
                .query_map(rusqlite::params![pid, day], |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
                })
                .map_err(|_| TaskError::InvalidData)?;
            for row in rows {
                claims.insert(row.map_err(|_| TaskError::InvalidData)?);
            }
        }
        self.refresh(entities, player, &counters, &claims, now)
    }
    /// Counters should include both the current server day and permanent counters.
    /// Claims contain (task id, period), where permanent period is `*`.
    pub fn refresh(
        &self,
        entities: &Entities,
        player: &mut Value,
        counters: &HashMap<String, i64>,
        claims: &HashSet<(i64, String)>,
        now_ms: i64,
    ) -> Result<bool, TaskError> {
        let day = player["privateDay"]
            .as_str()
            .ok_or(TaskError::InvalidData)?
            .to_owned();
        let hour = Utc
            .timestamp_millis_opt(now_ms)
            .single()
            .ok_or(TaskError::InvalidData)?
            .checked_add_signed(chrono::Duration::hours(7))
            .ok_or(TaskError::InvalidData)?
            .hour() as i64;
        let mut values = counters.clone();
        let roles = player
            .pointer("/team/roles")
            .and_then(Value::as_object)
            .ok_or(TaskError::InvalidData)?;
        let items = player
            .pointer("/bag/items")
            .and_then(Value::as_object)
            .ok_or(TaskError::InvalidData)?;
        let mut equipment = Vec::new();
        for r in roles.values() {
            for item in r["equipments"]
                .as_object()
                .ok_or(TaskError::InvalidData)?
                .values()
            {
                if item.is_object() && item["kindId"].as_i64().is_some_and(|v| v != 0) {
                    equipment.push(item);
                }
            }
        }
        let active: Vec<&Value> = items
            .values()
            .filter(|i| {
                let e = i["expireTime"].as_i64().unwrap_or(0);
                e == 0 || e >= now_ms
            })
            .collect();
        values.insert("roleCount".into(), roles.len() as i64);
        values.insert("totalPower".into(), int(&player["power"])?);
        values.insert("vip".into(), int(&player["vip"]["level"])?);
        values.insert(
            "guildLevel".into(),
            player["guildLevel"].as_i64().unwrap_or(0),
        );
        for typ in 1..=2 {
            let mut max = 0;
            if let Some(chapters) = player["smapStarMap"]
                .get(typ.to_string())
                .and_then(Value::as_object)
            {
                for chapter in chapters.values() {
                    for (k, v) in chapter.as_object().ok_or(TaskError::InvalidData)? {
                        if int(v)? > 0 {
                            max = max.max(k.parse::<i64>().map_err(|_| TaskError::InvalidData)?);
                        }
                    }
                }
            }
            values.insert(format!("mapType{typ}SmapId"), max);
        }
        for (metric, field) in [
            ("isWeekCard", "weekCardExpire"),
            ("isMonthCard", "monthCardExpire"),
            ("isBigMonthCard", "bigMonthCardExpire"),
            ("isYearCard", "yearCardExpire"),
        ] {
            values.insert(
                metric.into(),
                i64::from(player[field].as_i64().unwrap_or(0) > now_ms),
            );
        }
        for row in &self.rows {
            if let Some(require) = row["require"].as_object() {
                for key in require.keys() {
                    if values.contains_key(key) {
                        continue;
                    }
                    if let Some((category, n)) = category(key) {
                        let mut count = 0;
                        match category {
                            "roleColor" | "roleStar" | "roleLevel" => {
                                for role in roles.values() {
                                    let actual = if category == "roleColor" {
                                        let id = int(&role["kindId"])?;
                                        int(&entities
                                            .get(id)
                                            .map_err(|_| TaskError::InvalidData)?["color"])?
                                    } else if category == "roleStar" {
                                        int(&role["star"])?
                                    } else {
                                        int(&role["level"])?
                                    };
                                    if actual >= n {
                                        count += 1
                                    }
                                }
                            }
                            "evoItemLevel" => {
                                for item in &equipment {
                                    let id = int(&item["kindId"])?;
                                    if entities.get(id).map_err(|_| TaskError::InvalidData)?["type"]
                                        == "evolutionItem"
                                        && item["level"].as_i64().unwrap_or(0) >= n
                                    {
                                        count += 1
                                    }
                                }
                            }
                            "shipStar" => {
                                for item in &active {
                                    let id = int(&item["kindId"])?;
                                    if entities.get(id).map_err(|_| TaskError::InvalidData)?["type"]
                                        == "ship"
                                        && item["star"].as_i64().unwrap_or(0) >= n
                                    {
                                        count += 1
                                    }
                                }
                            }
                            "haveStone" => {
                                for item in active.iter().copied().chain(equipment.iter().copied())
                                {
                                    let id = int(&item["kindId"])?;
                                    let info =
                                        entities.get(id).map_err(|_| TaskError::InvalidData)?;
                                    if info["type"] == "stone" && int(&info["level"])? >= n {
                                        count += item["count"].as_i64().unwrap_or(1)
                                    }
                                }
                            }
                            _ => return Err(TaskError::InvalidData),
                        }
                        values.insert(key.clone(), count);
                    }
                }
            }
        }
        let mut grouped: HashMap<(i64, i64), Vec<&Value>> = HashMap::new();
        for row in &self.rows {
            let Some(typ) = row["type"].as_i64() else {
                continue;
            };
            if !(1..=3).contains(&typ) || !row["require"].is_object() {
                continue;
            }
            grouped
                .entry((typ, int(&row["groupId"])?))
                .or_default()
                .push(row);
        }
        let mut buckets: HashMap<i64, Map<String, Value>> =
            [(1, Map::new()), (2, Map::new()), (3, Map::new())]
                .into_iter()
                .collect();
        let level = int(&player["level"])?;
        for ((typ, group), mut rows) in grouped {
            rows.sort_by_key(|r| r["rankId"].as_i64().unwrap_or(i64::MAX));
            let scope = if typ == 2 { day.as_str() } else { "*" };
            let row = rows.into_iter().find(|r| {
                r["kindId"]
                    .as_i64()
                    .is_some_and(|id| !claims.contains(&(id, scope.to_string())))
            });
            let state = if let Some(row) = row {
                let mut complete = level >= int(&row["requireLevel"])?;
                let mut parts = Vec::new();
                for (name, min) in row["require"].as_object().ok_or(TaskError::InvalidData)? {
                    let min = int(min)?;
                    if name == "minHours" {
                        complete &= hour >= min;
                        continue;
                    }
                    if name == "maxHours" {
                        complete &= hour < min;
                        continue;
                    }
                    let actual = *values.get(name).unwrap_or(&0);
                    complete &= actual >= min;
                    parts.push(format!("{}/{}", actual.min(min), min));
                }
                json!({"taskId":row["kindId"],"show":parts.join(", "),"isComplete":complete})
            } else {
                json!({"taskId":0,"show":"","isComplete":false})
            };
            buckets
                .get_mut(&typ)
                .unwrap()
                .insert(group.to_string(), state);
        }
        let task = player
            .get_mut("task")
            .and_then(Value::as_object_mut)
            .ok_or(TaskError::InvalidData)?;
        let before = task.clone();
        for (typ, name) in [(1, "main"), (2, "daily"), (3, "achievement")] {
            task.insert(name.into(), Value::Object(buckets.remove(&typ).unwrap()));
        }
        task.entry("achievementPoint").or_insert(json!(0));
        Ok(*task != before)
    }
}
fn int(v: &Value) -> Result<i64, TaskError> {
    v.as_i64().ok_or(TaskError::InvalidData)
}
fn category(key: &str) -> Option<(&str, i64)> {
    let raw = key.strip_suffix("Count")?;
    for name in [
        "roleColor",
        "roleStar",
        "roleLevel",
        "evoItemLevel",
        "haveStone",
        "shipStar",
    ] {
        if let Some(n) = raw.strip_prefix(name) {
            if !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()) {
                return Some((name, n.parse().ok()?));
            }
        }
    }
    None
}
