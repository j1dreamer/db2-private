//! Schedule and progress rules for administrator-created events.
//! Times and metric records use the production database's Unix seconds.
use chrono::{Datelike, Duration, TimeZone, Utc};
use rusqlite::{params, Connection};
use serde_json::Value;

#[derive(Debug)]
pub enum EventRuleError {
    Invalid,
    Database(rusqlite::Error),
}
impl From<rusqlite::Error> for EventRuleError {
    fn from(value: rusqlite::Error) -> Self {
        Self::Database(value)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Window {
    pub start: i64,
    pub end: i64,
    pub period: String,
    pub active: bool,
}

pub fn window(event: &Value, now: i64) -> Result<Window, EventRuleError> {
    let start = event
        .get("start")
        .map_or(Some(0), Value::as_i64)
        .ok_or(EventRuleError::Invalid)?;
    let end = event
        .get("end")
        .map_or(Some(4_102_444_800), Value::as_i64)
        .ok_or(EventRuleError::Invalid)?;
    let step = match event
        .get("repeat")
        .and_then(Value::as_str)
        .unwrap_or("none")
    {
        "none" => 0,
        "daily" => 86_400,
        "weekly" => 604_800,
        _ => return Err(EventRuleError::Invalid),
    };
    let offset = if step == 0 {
        0
    } else {
        now.checked_sub(start)
            .ok_or(EventRuleError::Invalid)?
            .div_euclid(step)
            .max(0)
            .checked_mul(step)
            .ok_or(EventRuleError::Invalid)?
    };
    let start = start.checked_add(offset).ok_or(EventRuleError::Invalid)?;
    let mut end = end.checked_add(offset).ok_or(EventRuleError::Invalid)?;
    let until = event
        .get("until")
        .map_or(Some(0), Value::as_i64)
        .ok_or(EventRuleError::Invalid)?;
    let active = event
        .get("enabled")
        .map_or(Some(true), Value::as_bool)
        .ok_or(EventRuleError::Invalid)?
        && !event
            .get("deleted")
            .map_or(Some(false), Value::as_bool)
            .ok_or(EventRuleError::Invalid)?
        && start <= now
        && now < end
        && (until == 0 || now < until);
    if until != 0 {
        end = end.min(until);
    }
    let period = if step == 0 {
        "once".to_owned()
    } else {
        let local = Utc
            .timestamp_opt(start, 0)
            .single()
            .ok_or(EventRuleError::Invalid)?
            .checked_add_signed(Duration::hours(7))
            .ok_or(EventRuleError::Invalid)?;
        if step == 86_400 {
            format!("D:{}", local.format("%Y-%m-%d"))
        } else {
            let week = local.iso_week();
            format!("W:{}-{}", week.year(), week.week())
        }
    };
    Ok(Window {
        start,
        end,
        period,
        active,
    })
}

pub fn progress(
    db: &Connection,
    player: &Value,
    event: &Value,
    now: i64,
) -> Result<i64, EventRuleError> {
    let requirement = &event["requirement"];
    let metric = if requirement.is_null() {
        "none"
    } else {
        requirement["metric"]
            .as_str()
            .ok_or(EventRuleError::Invalid)?
    };
    let path: &[&str] = match metric {
        "none" => return Ok(0),
        "endless_floor" => &["endless", "topPassId"],
        "combat_power" => &["power"],
        "player_level" => &["level"],
        "vip_level" => &["vip", "level"],
        "expedition_floor" => &["expedition", "prePassId"],
        "six_expedition_floor" => &["expedition", "preSixPassId"],
        "gem_spent" | "adventure_wins" | "summon_draws" | "voucher_spent" => &[],
        _ => return Err(EventRuleError::Invalid),
    };
    if !path.is_empty() {
        return Ok(path
            .iter()
            .fold(player, |value, key| &value[*key])
            .as_i64()
            .unwrap_or(0)
            .max(0));
    }
    let player_id = player["id"].as_i64().ok_or(EventRuleError::Invalid)?;
    let w = window(event, now)?;
    Ok(db.query_row("SELECT coalesce(sum(amount),0) FROM event_metrics WHERE player=?1 AND metric=?2 AND created>=?3 AND created<?4 AND created<=?5", params![player_id, metric, w.start, w.end, now], |row| row.get(0))?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn windows_match_local_day_iso_week_and_expiry() {
        let daily =
            json!({"start":1704067200,"end":1704070800,"repeat":"daily","until":1704241000});
        assert_eq!(
            window(&daily, 1704153600).unwrap(),
            Window {
                start: 1704153600,
                end: 1704157200,
                period: "D:2024-01-02".into(),
                active: true
            }
        );
        assert!(!window(&daily, 1704157200).unwrap().active);
        assert!(!window(&daily, 1704241000).unwrap().active);
        let weekly = json!({"start":1609718400,"end":1609722000,"repeat":"weekly"});
        assert_eq!(window(&weekly, 1609718400).unwrap().period, "W:2021-1");
        assert!(
            !window(&json!({"start":1,"end":10,"deleted":true}), 5)
                .unwrap()
                .active
        );
    }
    #[test]
    fn progress_is_scoped_to_player_metric_window_and_now() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE event_metrics(player INTEGER, metric TEXT, amount INTEGER, created INTEGER); INSERT INTO event_metrics VALUES (1,'gem_spent',3,100),(1,'gem_spent',5,150),(1,'gem_spent',7,199),(1,'gem_spent',11,200),(2,'gem_spent',20,150),(1,'voucher_spent',40,150);").unwrap();
        let event = json!({"start":100,"end":200,"requirement":{"metric":"gem_spent","target":1}});
        assert_eq!(progress(&db, &json!({"id":1}), &event, 150).unwrap(), 8);
        assert_eq!(progress(&db, &json!({"id":1}), &event, 250).unwrap(), 15);
        assert_eq!(
            progress(
                &db,
                &json!({"id":1,"vip":{"level":6}}),
                &json!({"requirement":{"metric":"vip_level"}}),
                150
            )
            .unwrap(),
            6
        );
        assert!(progress(
            &db,
            &json!({"id":1}),
            &json!({"requirement":{"metric":"bogus"}}),
            150
        )
        .is_err());
    }
}
