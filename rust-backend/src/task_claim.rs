//! Task and activity-point reward claims inside the caller's SQLite transaction.
use crate::{catalog, drops, rewards::Rewards, state, tasks::Tasks};
use rusqlite::{OptionalExtension, Transaction};
use serde_json::{json, Map, Value};
use std::path::Path;
#[derive(Debug)]
pub enum ClaimError {
    Invalid,
    AlreadyClaimed,
    Data,
}
pub struct Claims {
    rows: Vec<Value>,
}
impl Claims {
    pub fn load(root: &Path) -> Result<Self, ClaimError> {
        Ok(Self {
            rows: catalog::table(root, "task").map_err(|_| ClaimError::Data)?,
        })
    }
    pub fn handle(
        &self,
        tx: &Transaction<'_>,
        tasks: &Tasks,
        rewards: &Rewards,
        player: &mut Value,
        route: &str,
        args: &Map<String, Value>,
        now: i64,
    ) -> Result<Value, ClaimError> {
        let before = player.clone();
        let mut p = player.clone();
        let pid = p["id"].as_i64().ok_or(ClaimError::Data)?;
        let mut boosted = false;
        let received = if route.ends_with("receiveTaskAward") {
            let id = args
                .get("taskId")
                .and_then(Value::as_i64)
                .filter(|n| (1..=1_000_000_000).contains(n))
                .ok_or(ClaimError::Invalid)?;
            let row = self
                .rows
                .iter()
                .find(|r| r["kindId"].as_i64() == Some(id))
                .ok_or(ClaimError::Invalid)?;
            let typ = row["type"].as_i64().ok_or(ClaimError::Data)?;
            let group = match typ {
                1 => "main",
                2 => "daily",
                3 => "achievement",
                _ => return Err(ClaimError::Invalid),
            };
            let group_id = row["groupId"].as_i64().ok_or(ClaimError::Data)?.to_string();
            let current = p["task"][group].get(&group_id).ok_or(ClaimError::Invalid)?;
            if current["taskId"].as_i64() != Some(id) || current["isComplete"] != true {
                return Err(ClaimError::AlreadyClaimed);
            }
            boosted = match args.get("isAd") {
                None => false,
                Some(Value::Bool(b)) => *b,
                _ => return Err(ClaimError::Invalid),
            };
            if boosted {
                if typ != 2 {
                    return Err(ClaimError::Invalid);
                }
                let today = p["privateDay"]
                    .as_str()
                    .ok_or(ClaimError::Data)?
                    .to_string();
                let tokens = p
                    .get_mut("privateLocalBoosts")
                    .and_then(Value::as_object_mut)
                    .ok_or(ClaimError::Invalid)?;
                let token = tokens.get("6").ok_or(ClaimError::Invalid)?;
                if token["day"].as_str() != Some(&today)
                    || token["expires"].as_i64().is_none_or(|v| v < now)
                {
                    return Err(ClaimError::Invalid);
                }
                tokens.shift_remove("6");
            }
            let scope = if typ == 2 {
                p["privateDay"].as_str().ok_or(ClaimError::Data)?
            } else {
                "*"
            };
            tx.execute(
                "INSERT INTO task_claims VALUES(?1,?2,?3)",
                rusqlite::params![pid, id, scope],
            )
            .map_err(|_| ClaimError::AlreadyClaimed)?;
            let mut entries =
                drops::description(&row["dropListDesc"]).map_err(|_| ClaimError::Data)?;
            if boosted {
                for entry in &mut entries {
                    let count = entry["count"]
                        .as_i64()
                        .ok_or(ClaimError::Data)?
                        .checked_mul(2)
                        .ok_or(ClaimError::Data)?;
                    entry["count"] = json!(count);
                }
            }
            let got = rewards
                .grant(&mut p, &entries, now)
                .map_err(|_| ClaimError::Data)?;
            let points = row["activePoint"].as_i64().unwrap_or(0) * (if boosted { 2 } else { 1 });
            for key in ["dailyActivePoint", "weeklyActivePoint"] {
                increment(&mut p["task"], key, points)?
            }
            increment(
                &mut p["task"],
                "achievementPoint",
                row["achievementPoint"].as_i64().unwrap_or(0),
            )?;
            got
        } else if route.ends_with("receiveTaskActiveAward") {
            let point = match args.get("point") {
                Some(Value::Number(v)) => v.as_i64(),
                Some(Value::String(s)) if s.len() <= 6 && s.bytes().all(|c| c.is_ascii_digit()) => {
                    s.parse::<i64>().ok().filter(|i| i.to_string() == *s)
                }
                _ => None,
            }
            .filter(|n| (1..=100000).contains(n))
            .ok_or(ClaimError::Invalid)?;
            let typ = args
                .get("type")
                .and_then(Value::as_str)
                .filter(|v| *v == "daily" || *v == "weekly")
                .ok_or(ClaimError::Invalid)?;
            let all = active_rewards(tx, rewards, typ)?;
            let items = all
                .get(&point.to_string())
                .and_then(Value::as_array)
                .filter(|v| !v.is_empty())
                .ok_or(ClaimError::Invalid)?;
            let task = p
                .get_mut("task")
                .and_then(Value::as_object_mut)
                .ok_or(ClaimError::Data)?;
            if task
                .get(&format!("{typ}ActivePoint"))
                .and_then(Value::as_i64)
                .is_none_or(|v| v < point)
            {
                return Err(ClaimError::Invalid);
            }
            let claimed = task
                .get("receivedPointMap")
                .and_then(|v| v.get(typ))
                .and_then(Value::as_object)
                .ok_or(ClaimError::Data)?;
            if claimed.get(&point.to_string()).is_some_and(truthy) {
                return Err(ClaimError::AlreadyClaimed);
            }
            let got = rewards
                .grant(&mut p, items, now)
                .map_err(|_| ClaimError::Data)?;
            p["task"]["receivedPointMap"][typ][point.to_string()] = json!(true);
            got
        } else {
            return Err(ClaimError::Invalid);
        };
        tasks
            .refresh_from_db(tx, &rewards.entities, &mut p, now)
            .map_err(|_| ClaimError::Data)?;
        let detail = json!({"player":pid,"route":route});
        tx.execute(
            "INSERT INTO audit(created,action,detail) VALUES(?1,'task_reward',?2)",
            rusqlite::params![now / 1000, detail.to_string()],
        )
        .map_err(|_| ClaimError::Data)?;
        let mut temp = Map::new();
        temp.insert("entityCountMap".into(), received);
        temp.insert("privateLocalReward".into(), json!(boosted));
        let result = state::delta(&before, &p, route, temp).map_err(|_| ClaimError::Data)?;
        *player = p;
        Ok(result)
    }
}
fn increment(v: &mut Value, k: &str, n: i64) -> Result<(), ClaimError> {
    let old = v[k].as_i64().ok_or(ClaimError::Data)?;
    v[k] = json!(old.checked_add(n).ok_or(ClaimError::Data)?);
    Ok(())
}
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_i64() != Some(0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}
fn active_rewards(tx: &Transaction<'_>, rewards: &Rewards, typ: &str) -> Result<Value, ClaimError> {
    let cfg = rewards
        .entities
        .constants()
        .pointer("/server/TASK/CONSTS/ACTIVE_REWARD_MAP")
        .and_then(|v| v.get(typ))
        .and_then(Value::as_object)
        .ok_or(ClaimError::Data)?;
    let mut base = Map::new();
    for (k, desc) in cfg {
        base.insert(
            k.clone(),
            Value::Array(drops::description(desc).map_err(|_| ClaimError::Data)?),
        );
    }
    if typ == "weekly" {
        return Ok(Value::Object(base));
    }
    let mut keys: Vec<String> = base.keys().cloned().collect();
    keys.sort_by_key(|k| k.parse::<i64>().unwrap_or(i64::MAX));
    let make = |mult: i64,
                material: i64,
                letters: i64,
                include: bool|
     -> Result<Map<String, Value>, ClaimError> {
        let mut map = base.clone();
        for (k, letter) in keys.iter().zip([125, 145, 151, 157]) {
            let items = map
                .get_mut(k)
                .and_then(Value::as_array_mut)
                .ok_or(ClaimError::Data)?;
            for item in items.iter_mut() {
                let n = item["count"]
                    .as_i64()
                    .ok_or(ClaimError::Data)?
                    .checked_mul(mult)
                    .ok_or(ClaimError::Data)?;
                item["count"] = json!(n);
            }
            if include {
                for (id, count) in [(121, material), (124, material), (letter, letters)] {
                    items.push(json!({"entityId":id,"count":count,"extra":{}}));
                }
            }
        }
        Ok(map)
    };
    let defaults = make(30, 30, 3, true)?;
    let old = make(10, 10, 1, true)?;
    let legacy = make(10, 0, 0, false)?;
    let saved: Option<String> = tx
        .query_row(
            "SELECT data FROM ops_records WHERE key='economy:dailyActiveRewards'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|_| ClaimError::Data)?;
    let saved: Value = match saved {
        Some(s) => serde_json::from_str(&s).map_err(|_| ClaimError::Data)?,
        None => Value::Object(defaults.clone()),
    };
    let mut result = Map::new();
    for k in keys {
        let d = defaults.get(&k).ok_or(ClaimError::Data)?;
        let val = saved.get(&k).unwrap_or(d);
        result.insert(
            k.clone(),
            if Some(val) == old.get(&k) || Some(val) == legacy.get(&k) {
                d.clone()
            } else {
                val.clone()
            },
        );
    }
    Ok(Value::Object(result))
}
