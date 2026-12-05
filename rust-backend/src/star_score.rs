//! ScorePoint Star Sign event: persisted configuration, display and atomic draws.
use crate::{
    activity_config, custom_event_rules, inventory, rewards::Rewards, storage::WriteError,
};
use chrono::{Datelike, Duration, TimeZone, Utc};
use rand::Rng;
use rusqlite::{OptionalExtension, Transaction};
use serde_json::{json, Map, Value};

const STAR: &str = "scorePointStarSign";
fn cfg(tx: &Transaction<'_>, name: &str) -> Result<Value, WriteError> {
    let raw: Option<String> = tx
        .query_row(
            "SELECT data FROM ops_records WHERE key=?1",
            [format!("activity:{name}")],
            |r| r.get(0),
        )
        .optional()?;
    raw.map(|s| serde_json::from_str(&s).map_err(WriteError::from))
        .transpose()
        .map(|x| x.unwrap_or_else(|| json!({})))
}
fn defaults() -> (Vec<Value>, Vec<Value>, Vec<Value>) {
    let pool = [
        (61001, 200, 25),
        (61002, 200, 25),
        (61003, 2, 5),
        (61013, 1, 9),
        (61023, 1, 9),
        (61033, 1, 9),
        (61043, 1, 9),
        (61053, 1, 9),
    ]
    .into_iter()
    .map(|(id, n, w)| json!({"entityId":id,"count":n,"extra":{},"weight":w}))
    .collect();
    let scores = vec![json!(10), json!(30), json!(50), json!(100), json!(200)];
    let reward = |id, n| json!({"entityId":id,"count":n,"extra":{}});
    let boxes = vec![
        json!([reward(61003, 5), reward(61001, 500)]),
        json!([reward(61003, 8), reward(61002, 1000)]),
        json!([reward(61003, 10), reward(61001, 1500)]),
        json!([reward(61003, 15), reward(61002, 3000)]),
        json!([reward(61003, 20), reward(61001, 5000), reward(61002, 5000)]),
    ];
    (pool, scores, boxes)
}
fn frieza_defaults(
    tx: &Transaction<'_>,
) -> Result<(Vec<Value>, Vec<Value>, Vec<Value>), WriteError> {
    let raw: Option<String> = tx
        .query_row(
            "SELECT data FROM ops_records WHERE key='wheel-prizes'",
            [],
            |r| r.get(0),
        )
        .optional()?;
    let stored: Value = raw
        .map(|v| serde_json::from_str(&v))
        .transpose()?
        .unwrap_or_else(|| json!([]));
    let fallback = json!([
        [101, 5000, 30],
        [20001, 5, 20],
        [23001, 5, 15],
        [119, 1, 10],
        [120, 1, 2],
        [21001, 2, 10],
        [102, 50, 5],
        [113, 2, 8]
    ]);
    let rows = stored
        .as_array()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| fallback.as_array().unwrap());
    let pool = rows
        .iter()
        .map(|row| {
            let row = row
                .as_array()
                .filter(|v| v.len() == 3)
                .ok_or(WriteError::Rejected)?;
            Ok(json!({"entityId":row[0],"count":row[1],"extra":{},"weight":row[2]}))
        })
        .collect::<Result<Vec<_>, WriteError>>()?;
    let scores = [10, 30, 50, 100, 200]
        .into_iter()
        .map(|v| json!(v))
        .collect();
    let boxes = [(113, 2), (119, 1), (120, 1), (120, 2), (120, 3)]
        .into_iter()
        .map(|(id, count)| json!([{"entityId":id,"count":count,"extra":{}}]))
        .collect();
    Ok((pool, scores, boxes))
}
fn values(
    tx: &Transaction<'_>,
    config: &Value,
    name: &str,
) -> Result<(Vec<Value>, Vec<Value>, Vec<Value>), WriteError> {
    let (default_pool, default_scores, default_boxes) = if name == STAR {
        defaults()
    } else if name == "scorePoint1" {
        frieza_defaults(tx)?
    } else {
        (
            crate::recruit_reference::pool(name).ok_or(WriteError::Rejected)?,
            crate::recruit_reference::SCORES
                .into_iter()
                .map(|v| json!(v))
                .collect(),
            crate::recruit_reference::milestones(name).ok_or(WriteError::Rejected)?,
        )
    };
    let options = &config["options"];
    let pool = options["pool"]
        .as_array()
        .filter(|x| !x.is_empty())
        .cloned()
        .unwrap_or(default_pool);
    let scores = options["scores"]
        .as_array()
        .cloned()
        .unwrap_or(default_scores);
    let boxes = options["boxes"]
        .as_array()
        .cloned()
        .unwrap_or(default_boxes);
    if pool.is_empty()
        || scores.is_empty()
        || scores.len() != boxes.len()
        || scores.iter().any(|v| v.as_i64().is_none_or(|n| n <= 0))
        || pool
            .iter()
            .any(|v| v["weight"].as_u64().is_none_or(|n| n == 0))
    {
        return Err(WriteError::Rejected);
    }
    Ok((pool, scores, boxes))
}
pub fn refresh(tx: &Transaction<'_>, p: &mut Value, now: i64) -> Result<(), WriteError> {
    for name in [STAR, "scorePoint1", "scorePoint2", "scorePoint3"] {
        refresh_one(tx, p, now, name)?;
    }
    Ok(())
}
fn refresh_one(
    tx: &Transaction<'_>,
    p: &mut Value,
    now: i64,
    name: &str,
) -> Result<(), WriteError> {
    let cfg = cfg(tx, name)?;
    let (pool, scores, boxes) = values(tx, &cfg, name)?;
    let local = Utc
        .timestamp_millis_opt(now)
        .single()
        .ok_or(WriteError::Rejected)?
        .checked_add_signed(Duration::hours(7))
        .ok_or(WriteError::Rejected)?;
    let day = now
        .checked_add(25_200_000)
        .and_then(|v| v.div_euclid(86_400_000).checked_mul(86_400_000))
        .and_then(|v| v.checked_sub(25_200_000))
        .ok_or(WriteError::Rejected)?;
    let mut start = day
        .checked_sub(local.weekday().num_days_from_monday() as i64 * 86_400_000)
        .ok_or(WriteError::Rejected)?;
    let mut end = start.checked_add(604_800_000).ok_or(WriteError::Rejected)?;
    let week_start = start;
    let week_end = end;
    if name != STAR {
        crate::recruit_progress::prepare(tx, p, name, week_start, week_end, now)?;
    }
    if cfg.get("start").is_some() {
        let w = custom_event_rules::window(&cfg, now.div_euclid(1000))
            .map_err(|_| WriteError::Rejected)?;
        start = w.start.checked_mul(1000).ok_or(WriteError::Rejected)?;
        end = w.end.checked_mul(1000).ok_or(WriteError::Rejected)?;
    }
    if !activity_config::is_open(&cfg, now).map_err(|_| WriteError::Rejected)? {
        start = 0;
        end = 1;
    }
    let mut descriptions = Vec::new();
    for row in &pool {
        let mut reward = row.clone();
        let weight = reward
            .as_object_mut()
            .and_then(|v| v.remove("weight"))
            .ok_or(WriteError::Rejected)?;
        descriptions.push(format!(
            "{}_W{}",
            activity_config::description(&json!([reward])).map_err(|_| WriteError::Rejected)?,
            weight.as_u64().ok_or(WriteError::Rejected)?
        ));
    }
    let box_descriptions = boxes
        .iter()
        .map(|v| activity_config::description(v).map_err(|_| WriteError::Rejected))
        .collect::<Result<Vec<_>, _>>()?;
    let score = p["privateActivities"]["weekly"]["score"][name]
        .as_i64()
        .unwrap_or(0);
    let received = p["privateActivities"]["weekly"]["boxes"][name]
        .as_object()
        .cloned()
        .unwrap_or_default();
    let ranking = if name == STAR {
        vec![]
    } else {
        cfg["options"]["ranking"].as_array().cloned().unwrap_or_else(||crate::recruit_reference::ranking(name)).iter().map(|r|Ok(json!({"rankBegin":r["rankBegin"],"rankEnd":r["rankEnd"],"limit":r["limit"],"dropListDesc":activity_config::description(&r["rewards"]).map_err(|_|WriteError::Rejected)?}))).collect::<Result<Vec<_>,WriteError>>()?
    };
    let ticket = match name {
        "scorePoint1" => 90,
        "scorePoint2" => 91,
        "scorePoint3" => 92,
        _ => 61003,
    };
    let item = json!({"name":name,"desc":cfg["description"].as_str().filter(|v|!v.is_empty()).unwrap_or("Private score draw"),"costMoneyId":ticket,"rdDropListDesc":descriptions.join(","),"needScoresDesc":serde_json::to_string(&scores)?,"boxDropListDescs":box_descriptions,"start_time":start,"end_time":end,"rewards":ranking});
    let activity = p["activity"].as_object_mut().ok_or(WriteError::Rejected)?;
    activity.entry("scorePointInfoMap").or_insert_with(||json!({})).as_object_mut().ok_or(WriteError::Rejected)?.insert(name.into(),json!({"activityName":name,"score":score,"receivedScoreMap":received,"isReset":false,"activityItem":item}));
    p.as_object_mut()
        .ok_or(WriteError::Rejected)?
        .entry("rankScores")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or(WriteError::Rejected)?
        .insert(format!("{name}_score"), json!(score));
    Ok(())
}
pub fn act(
    tx: &Transaction<'_>,
    p: &mut Value,
    rewards: &Rewards,
    action: &str,
    args: &Map<String, Value>,
    now: i64,
) -> Result<Map<String, Value>, WriteError> {
    let name = args
        .get("activityName")
        .and_then(Value::as_str)
        .filter(|n| [STAR, "scorePoint1", "scorePoint2", "scorePoint3"].contains(n))
        .ok_or(WriteError::Rejected)?;
    let config = cfg(tx, name)?;
    if !activity_config::is_open(&config, now).map_err(|_| WriteError::Rejected)? {
        return Err(WriteError::Rejected);
    }
    let (pool, scores, boxes) = values(tx, &config, name)?;
    let weekly = &p["privateActivities"]["weekly"];
    let score = weekly["score"][name].as_i64().unwrap_or(0);
    let mut temp = Map::new();
    let awards = if action == "scorePoint" {
        let times = args
            .get("times")
            .and_then(Value::as_i64)
            .filter(|n| [1, 10, 100].contains(n))
            .ok_or(WriteError::Rejected)?;
        inventory::consume(
            p,
            match name {
                "scorePoint1" => 90,
                "scorePoint2" => 91,
                "scorePoint3" => 92,
                _ => 61003,
            },
            times,
            now,
        )
        .map_err(|_| WriteError::Rejected)?;
        let total = pool
            .iter()
            .try_fold(0u64, |acc, row| acc.checked_add(row["weight"].as_u64()?))
            .filter(|v| *v > 0)
            .ok_or(WriteError::Rejected)?;
        let mut rng = rand::rngs::OsRng;
        let mut out = Vec::new();
        for _ in 0..times {
            let mut draw = rng.gen_range(0..total);
            let mut chosen = None;
            for row in &pool {
                let weight = row["weight"].as_u64().ok_or(WriteError::Rejected)?;
                if draw < weight {
                    chosen = Some(row.clone());
                    break;
                }
                draw -= weight;
            }
            let mut row = chosen.ok_or(WriteError::Rejected)?;
            row.as_object_mut()
                .ok_or(WriteError::Rejected)?
                .remove("weight");
            out.push(row);
        }
        p["privateActivities"]["weekly"]["score"][name] = json!(score
            .checked_add(
                times
                    .checked_mul(if name == STAR { 1 } else { 10 })
                    .ok_or(WriteError::Rejected)?
            )
            .ok_or(WriteError::Rejected)?);
        temp.insert("dropList".into(), json!(out));
        out
    } else if action == "receiveScorePointBoxReward" {
        let target = args
            .get("score")
            .and_then(Value::as_i64)
            .filter(|v| *v > 0)
            .ok_or(WriteError::Rejected)?;
        let index = scores
            .iter()
            .position(|v| v.as_i64() == Some(target))
            .ok_or(WriteError::Rejected)?;
        if score < target
            || p["privateActivities"]["weekly"]["boxes"][name][target.to_string()] == true
        {
            return Err(WriteError::Rejected);
        }
        let rows = boxes[index]
            .as_array()
            .filter(|v| !v.is_empty())
            .cloned()
            .ok_or(WriteError::Rejected)?;
        let obj = p["privateActivities"]["weekly"]["boxes"]
            .as_object_mut()
            .ok_or(WriteError::Rejected)?;
        obj.entry(name)
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or(WriteError::Rejected)?
            .insert(target.to_string(), json!(true));
        rows
    } else {
        return Err(WriteError::Rejected);
    };
    let counts = rewards
        .grant(p, &awards, now)
        .map_err(|_| WriteError::Rejected)?;
    temp.insert("entityCountMap".into(), counts);
    if name != STAR {
        let local = Utc
            .timestamp_millis_opt(now)
            .single()
            .ok_or(WriteError::Rejected)?
            .checked_add_signed(Duration::hours(7))
            .ok_or(WriteError::Rejected)?;
        let day = now
            .checked_add(25_200_000)
            .and_then(|v| v.div_euclid(86_400_000).checked_mul(86_400_000))
            .and_then(|v| v.checked_sub(25_200_000))
            .ok_or(WriteError::Rejected)?;
        let start = day
            .checked_sub(local.weekday().num_days_from_monday() as i64 * 86_400_000)
            .ok_or(WriteError::Rejected)?;
        crate::recruit_progress::record(
            tx,
            p,
            name,
            start,
            start.checked_add(604_800_000).ok_or(WriteError::Rejected)?,
            now,
        )?;
    }
    refresh(tx, p, now)?;
    let player = p["id"].as_i64().ok_or(WriteError::Rejected)?;
    tx.execute("INSERT INTO audit(created,action,detail) VALUES(?1,'private_activity',?2)",rusqlite::params![now/1000,json!({"player":player,"route":format!("logic.playerHandler.{action}"),"args":args,"rewards":awards}).to_string()])?;
    Ok(temp)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frieza_pool_uses_legacy_default_global_and_event_overrides() {
        let mut db = rusqlite::Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE ops_records(key TEXT PRIMARY KEY,data TEXT)")
            .unwrap();
        let tx = db.transaction().unwrap();
        let (pool, scores, boxes) = values(&tx, &json!({}), "scorePoint1").unwrap();
        assert_eq!(pool.len(), 8);
        assert_eq!(
            pool[0],
            json!({"entityId":101,"count":5000,"extra":{},"weight":30})
        );
        assert_eq!(
            scores,
            json!([10, 30, 50, 100, 200]).as_array().unwrap().clone()
        );
        assert_eq!(boxes[0], json!([{"entityId":113,"count":2,"extra":{}}]));
        tx.execute(
            "INSERT INTO ops_records VALUES('wheel-prizes',?1)",
            [json!([[61001, 2, 5]]).to_string()],
        )
        .unwrap();
        let (pool, _, _) = values(&tx, &json!({}), "scorePoint1").unwrap();
        assert_eq!(
            pool[0],
            json!({"entityId":61001,"count":2,"extra":{},"weight":5})
        );
        let config = json!({"options":{"pool":[{"entityId":119,"count":1,"extra":{},"weight":1}],"scores":[20],"boxes":[[{"entityId":120,"count":2,"extra":{}}]]}});
        let (pool, scores, _) = values(&tx, &config, "scorePoint1").unwrap();
        assert_eq!(pool[0]["entityId"], 119);
        assert_eq!(scores[0], 20);
    }
}
