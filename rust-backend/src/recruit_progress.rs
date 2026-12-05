//! Durable recruitment progress and ranking score storage for the existing schema.
//! Settlement and client RPC integration are handled separately.
use crate::{activity_config, custom_event_rules, recruit_reference, storage::WriteError};
use rusqlite::{params, OptionalExtension, Transaction};
use serde_json::{json, Value};

fn config(tx: &Transaction<'_>, name: &str) -> Result<Value, WriteError> {
    if !matches!(name, "scorePoint1" | "scorePoint2" | "scorePoint3") {
        return Err(WriteError::Rejected);
    }
    let raw: Option<String> = tx
        .query_row(
            "SELECT data FROM ops_records WHERE key=?1",
            [format!("activity:{name}")],
            |r| r.get(0),
        )
        .optional()?;
    raw.map(|s| serde_json::from_str(&s).map_err(WriteError::from))
        .transpose()
        .map(|v| v.unwrap_or_else(|| json!({})))
}
pub fn interval(
    config: &Value,
    week_start_ms: i64,
    week_end_ms: i64,
    now_ms: i64,
) -> Result<(String, i64, bool), WriteError> {
    if config.get("start").is_some() {
        let w = custom_event_rules::window(config, now_ms.div_euclid(1000))
            .map_err(|_| WriteError::Rejected)?;
        Ok((w.start.to_string(), w.end, w.active))
    } else {
        Ok((
            week_start_ms.div_euclid(1000).to_string(),
            week_end_ms.div_euclid(1000),
            activity_config::is_open(config, now_ms).map_err(|_| WriteError::Rejected)?,
        ))
    }
}
pub fn prepare(
    tx: &Transaction<'_>,
    p: &mut Value,
    name: &str,
    week_start_ms: i64,
    week_end_ms: i64,
    now_ms: i64,
) -> Result<(String, i64), WriteError> {
    let cfg = config(tx, name)?;
    let (period, end, active) = interval(&cfg, week_start_ms, week_end_ms, now_ms)?;
    let state = p["privateActivities"]
        .as_object_mut()
        .ok_or(WriteError::Rejected)?;
    let weekly = state
        .get("weekly")
        .and_then(Value::as_object)
        .ok_or(WriteError::Rejected)?;
    let score = weekly
        .get("score")
        .and_then(Value::as_object)
        .ok_or(WriteError::Rejected)?
        .get(name)
        .cloned();
    let boxes = weekly
        .get("boxes")
        .and_then(Value::as_object)
        .ok_or(WriteError::Rejected)?
        .get(name)
        .cloned()
        .unwrap_or_else(|| json!({}));
    let progress = state
        .entry("recruitProgress")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or(WriteError::Rejected)?;
    let old = progress.entry(name).or_insert_with(
        || json!({"period":period,"score":score.clone().unwrap_or_else(||json!(0)),"boxes":boxes}),
    );
    if old["period"].as_str() != Some(&period) && active {
        *old = json!({"period":period,"score":0,"boxes":{}});
    } else if let Some(value) = score {
        old["score"] = value;
        old["boxes"] = boxes;
    }
    let result_score = old["score"]
        .as_i64()
        .filter(|v| *v >= 0)
        .ok_or(WriteError::Rejected)?;
    let result_boxes = old["boxes"]
        .as_object()
        .cloned()
        .ok_or(WriteError::Rejected)?;
    let weekly = state
        .get_mut("weekly")
        .and_then(Value::as_object_mut)
        .ok_or(WriteError::Rejected)?;
    let scores = weekly
        .get_mut("score")
        .and_then(Value::as_object_mut)
        .ok_or(WriteError::Rejected)?;
    if result_score == 0 {
        scores.remove(name);
    } else {
        scores.insert(name.into(), json!(result_score));
    }
    let boxes = weekly
        .get_mut("boxes")
        .and_then(Value::as_object_mut)
        .ok_or(WriteError::Rejected)?;
    if result_boxes.is_empty() {
        boxes.remove(name);
    } else {
        boxes.insert(name.into(), Value::Object(result_boxes));
    }
    Ok((period, end))
}
pub fn record(
    tx: &Transaction<'_>,
    p: &mut Value,
    name: &str,
    week_start_ms: i64,
    week_end_ms: i64,
    now_ms: i64,
) -> Result<(), WriteError> {
    let cfg = config(tx, name)?;
    let (period, end, _) = interval(&cfg, week_start_ms, week_end_ms, now_ms)?;
    let score = p["privateActivities"]["weekly"]["score"][name]
        .as_i64()
        .unwrap_or(0);
    if score < 0 {
        return Err(WriteError::Rejected);
    }
    let boxes = p["privateActivities"]["weekly"]["boxes"][name]
        .as_object()
        .cloned()
        .unwrap_or_default();
    p["privateActivities"]["recruitProgress"]
        .as_object_mut()
        .ok_or(WriteError::Rejected)?
        .insert(
            name.into(),
            json!({"period":period,"score":score,"boxes":boxes}),
        );
    if score > 0 {
        let id = p["id"].as_i64().ok_or(WriteError::Rejected)?;
        let ranking = cfg["options"]["ranking"]
            .as_array()
            .cloned()
            .unwrap_or_else(|| recruit_reference::ranking(name));
        tx.execute("INSERT INTO recruit_periods(name,period,end,ranking) VALUES(?1,?2,?3,?4) ON CONFLICT(name,period) DO UPDATE SET end=excluded.end,ranking=excluded.ranking WHERE settled=0",params![name,period,end,serde_json::to_string(&ranking)?])?;
        tx.execute("INSERT INTO recruit_scores(name,period,player,score) VALUES(?1,?2,?3,?4) ON CONFLICT(name,period,player) DO UPDATE SET score=excluded.score",params![name,period,id,score])?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    #[test]
    fn progress_survives_week_change_and_resets_for_new_active_period() {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE ops_records(key TEXT PRIMARY KEY,data TEXT);CREATE TABLE recruit_periods(name TEXT,period TEXT,end INTEGER,ranking TEXT,settled INTEGER DEFAULT 0,PRIMARY KEY(name,period));CREATE TABLE recruit_scores(name TEXT,period TEXT,player INTEGER,score INTEGER,PRIMARY KEY(name,period,player));").unwrap();
        let cfg = json!({"start":100,"end":1000,"repeat":"none","enabled":true});
        db.execute(
            "INSERT INTO ops_records VALUES('activity:scorePoint2',?1)",
            [cfg.to_string()],
        )
        .unwrap();
        let mut p = json!({"id":1,"privateActivities":{"weekly":{"score":{"scorePoint2":100},"boxes":{"scorePoint2":{"100":true}}}}});
        let tx = db.transaction().unwrap();
        prepare(&tx, &mut p, "scorePoint2", 0, 604800000, 200000).unwrap();
        record(&tx, &mut p, "scorePoint2", 0, 604800000, 200000).unwrap();
        assert_eq!(
            tx.query_row("SELECT score FROM recruit_scores", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            100
        );
        p["privateActivities"]["weekly"] = json!({"score":{},"boxes":{}});
        prepare(&tx, &mut p, "scorePoint2", 604800000, 1209600000, 300000).unwrap();
        assert_eq!(
            p["privateActivities"]["weekly"]["score"]["scorePoint2"],
            100
        );
        assert_eq!(
            p["privateActivities"]["weekly"]["boxes"]["scorePoint2"]["100"],
            true
        );
        let changed = json!({"start":200,"end":1000,"repeat":"none","enabled":true});
        tx.execute(
            "UPDATE ops_records SET data=?1 WHERE key='activity:scorePoint2'",
            [changed.to_string()],
        )
        .unwrap();
        prepare(&tx, &mut p, "scorePoint2", 604800000, 1209600000, 300000).unwrap();
        assert!(p["privateActivities"]["weekly"]["score"]
            .get("scorePoint2")
            .is_none());
        assert!(p["privateActivities"]["weekly"]["boxes"]
            .get("scorePoint2")
            .is_none());
    }
}
