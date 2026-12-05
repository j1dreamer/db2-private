//! Configurable eight-slot event wheels and atomic spins.
use crate::{activity_config, inventory, player_ops, rewards::Rewards, storage::WriteError};
use chrono::{Datelike, Duration, TimeZone, Utc};
use rand::Rng;
use rusqlite::{OptionalExtension, Transaction};
use serde_json::{json, Map, Value};
const KINDS: [(&str, i64); 5] = [
    ("luck", 113),
    ("vip", 114),
    ("svip", 117),
    ("shen", 89),
    ("pay", 88),
];
fn read(tx: &Transaction<'_>, key: &str) -> Result<Value, WriteError> {
    let raw: Option<String> = tx
        .query_row("SELECT data FROM ops_records WHERE key=?1", [key], |r| {
            r.get(0)
        })
        .optional()?;
    raw.map(|s| serde_json::from_str(&s).map_err(WriteError::from))
        .transpose()
        .map(|v| v.unwrap_or_else(|| json!({})))
}
fn prizes(tx: &Transaction<'_>, kind: &str) -> Result<Vec<Value>, WriteError> {
    let local = read(tx, &format!("wheel-prizes:{kind}"))?;
    let global = read(tx, "wheel-prizes")?;
    let default = json!([
        [101, 5000, 30],
        [20001, 5, 20],
        [23001, 5, 15],
        [119, 1, 10],
        [120, 1, 2],
        [21001, 2, 10],
        [102, 50, 5],
        [113, 2, 8]
    ]);
    let rows = local
        .as_array()
        .filter(|v| !v.is_empty())
        .or_else(|| global.as_array().filter(|v| !v.is_empty()))
        .unwrap_or_else(|| default.as_array().unwrap());
    if rows.len() != 8 {
        return Err(WriteError::Rejected);
    }
    rows.iter()
        .map(|v| {
            let a = v
                .as_array()
                .filter(|a| a.len() == 3)
                .ok_or(WriteError::Rejected)?;
            let id = a[0]
                .as_i64()
                .filter(|v| *v > 0)
                .ok_or(WriteError::Rejected)?;
            let count = a[1]
                .as_i64()
                .filter(|v| *v > 0)
                .ok_or(WriteError::Rejected)?;
            let weight = a[2]
                .as_u64()
                .filter(|v| *v > 0)
                .ok_or(WriteError::Rejected)?;
            Ok(json!({"entityId":id,"count":count,"extra":{},"weight":weight}))
        })
        .collect()
}
pub fn refresh(tx: &Transaction<'_>, p: &mut Value, now: i64) -> Result<(), WriteError> {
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
    let end = day
        .checked_add((7 - local.weekday().num_days_from_monday() as i64) * 86_400_000)
        .ok_or(WriteError::Rejected)?;
    let mut dial = Map::new();
    for (kind, _) in KINDS {
        let config = read(tx, &format!("activity:dial:{kind}"))?;
        let shown = activity_config::is_open(&config, now).map_err(|_| WriteError::Rejected)?
            && config.get("showIcon").map_or(true, |v| v == true);
        let mut desc = Vec::new();
        if shown {
            for row in prizes(tx, kind)? {
                desc.push(format!(
                    "{}x{}_W{}",
                    row["entityId"], row["count"], row["weight"]
                ));
            }
        }
        dial.insert(format!("{kind}Desc"), json!(desc.join(",")));
    }
    let used = p["privateActivities"]["daily"]["dial"]["pay"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    dial.insert("shenEndTime".into(), json!(end));
    dial.insert("payGetTicketNeedMoney".into(), json!(1));
    dial.insert("payFirstRunNeedGoodsId".into(), json!(4));
    dial.insert("payRunNeedGoodsId".into(), json!(4));
    dial.insert(
        "payData".into(),
        json!({"receiveIdxs":used,"todayTopUpMoney":0,"todayGetFull":used.len()==8}),
    );
    p["activity"]
        .as_object_mut()
        .ok_or(WriteError::Rejected)?
        .insert("dial".into(), Value::Object(dial));
    Ok(())
}
pub fn spin(
    tx: &Transaction<'_>,
    p: &mut Value,
    rewards: &Rewards,
    args: &Map<String, Value>,
    now: i64,
) -> Result<Map<String, Value>, WriteError> {
    let kind = args
        .get("type")
        .and_then(Value::as_str)
        .ok_or(WriteError::Rejected)?;
    let currency = KINDS
        .iter()
        .find(|(name, _)| *name == kind)
        .map(|(_, id)| *id)
        .ok_or(WriteError::Rejected)?;
    let config = read(tx, &format!("activity:dial:{kind}"))?;
    if !activity_config::is_open(&config, now).map_err(|_| WriteError::Rejected)? {
        return Err(WriteError::Rejected);
    }
    let times = args
        .get("times")
        .and_then(Value::as_i64)
        .filter(|v| [1, 10].contains(v))
        .ok_or(WriteError::Rejected)?;
    let ad = args
        .get("isAd")
        .map_or(Some(false), Value::as_bool)
        .ok_or(WriteError::Rejected)?;
    if ad {
        if kind != "luck" || times != 1 {
            return Err(WriteError::Rejected);
        }
        player_ops::consume_boost(p, 3, now).map_err(|_| WriteError::Rejected)?;
    } else {
        inventory::consume(p, currency, times, now).map_err(|_| WriteError::Rejected)?;
    }
    let pool = prizes(tx, kind)?;
    let mut used = if kind == "pay" {
        p["privateActivities"]["daily"]["dial"]["pay"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    } else {
        vec![]
    };
    let mut chosen = Vec::new();
    let mut loot = Vec::new();
    let mut rng = rand::rngs::OsRng;
    for _ in 0..times {
        let candidates: Vec<_> = pool
            .iter()
            .enumerate()
            .filter(|(i, _)| kind != "pay" || !used.contains(&json!(i)))
            .collect();
        let total = candidates
            .iter()
            .try_fold(0u64, |v, (_, r)| v.checked_add(r["weight"].as_u64()?))
            .filter(|v| *v > 0)
            .ok_or(WriteError::Rejected)?;
        let mut draw = rng.gen_range(0..total);
        let mut hit = None;
        for (idx, row) in candidates {
            let w = row["weight"].as_u64().ok_or(WriteError::Rejected)?;
            if draw < w {
                hit = Some((idx, row.clone()));
                break;
            }
            draw -= w;
        }
        let (idx, mut row) = hit.ok_or(WriteError::Rejected)?;
        row.as_object_mut()
            .ok_or(WriteError::Rejected)?
            .remove("weight");
        chosen.push(idx);
        loot.push(row);
        if kind == "pay" {
            used.push(json!(idx));
        }
    }
    if kind == "pay" {
        p["privateActivities"]["daily"]["dial"]
            .as_object_mut()
            .ok_or(WriteError::Rejected)?
            .insert("pay".into(), json!(used));
    }
    let counts = rewards
        .grant(p, &loot, now)
        .map_err(|_| WriteError::Rejected)?;
    refresh(tx, p, now)?;
    let id = p["id"].as_i64().ok_or(WriteError::Rejected)?;
    tx.execute(
        "INSERT INTO audit(created,action,detail) VALUES(?1,'private_activity',?2)",
        rusqlite::params![
            now / 1000,
            json!({"player":id,"route":"logic.playerHandler.rollDial","args":args,"rewards":loot})
                .to_string()
        ],
    )?;
    Ok(Map::from_iter([
        ("idxs".into(), json!(chosen)),
        ("idx".into(), json!(chosen[0])),
        ("dropList".into(), json!(loot)),
        ("entityCountMap".into(), counts),
    ]))
}
