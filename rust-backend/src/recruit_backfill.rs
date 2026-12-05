//! One-time migration of existing recruitment scores into persistent ranking tables.
use crate::{recruit_progress, storage::WriteError};
use chrono::{Datelike, Duration, TimeZone, Utc};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde_json::{json, Value};

const MARKER: &str = "recruit-ranking-migration-v1";
const NAMES: [&str; 3] = ["scorePoint1", "scorePoint2", "scorePoint3"];

/// Migration runs under one immediate transaction. It is safe to retry after
/// interruption; the existing Python marker prevents repeating a prior migration.
pub fn backfill(db: &mut Connection, now_ms: i64) -> Result<usize, WriteError> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let exists: Option<String> = tx
        .query_row("SELECT data FROM ops_records WHERE key=?1", [MARKER], |r| {
            r.get(0)
        })
        .optional()?;
    if exists.is_some() {
        return Ok(0);
    }
    let local = Utc
        .timestamp_millis_opt(now_ms)
        .single()
        .ok_or(WriteError::Rejected)?
        .checked_add_signed(Duration::hours(7))
        .ok_or(WriteError::Rejected)?;
    let weekday = local.weekday().num_days_from_monday() as i64;
    let monday = local
        .date_naive()
        .checked_sub_signed(Duration::days(weekday))
        .ok_or(WriteError::Rejected)?
        .format("%Y-%m-%d")
        .to_string();
    let day = now_ms
        .checked_add(25_200_000)
        .and_then(|v| v.div_euclid(86_400_000).checked_mul(86_400_000))
        .and_then(|v| v.checked_sub(25_200_000))
        .ok_or(WriteError::Rejected)?;
    let ws = day
        .checked_sub(weekday * 86_400_000)
        .ok_or(WriteError::Rejected)?;
    let we = ws.checked_add(604_800_000).ok_or(WriteError::Rejected)?;
    let mut stmt = tx.prepare("SELECT id,data FROM players ORDER BY id")?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(stmt);
    let mut migrated = 0;
    for (id, raw) in rows {
        let mut p: Value = serde_json::from_str(&raw)?;
        if p["id"].as_i64() != Some(id) {
            return Err(WriteError::Rejected);
        }
        if p["isBan"] == true || p["isBan"].as_i64().is_some_and(|v| v != 0) {
            continue;
        }
        // Profiles without activity state have no stored score to migrate.
        if p["privateActivities"].is_null() {
            continue;
        }
        let state = p["privateActivities"]
            .as_object_mut()
            .ok_or(WriteError::Rejected)?;
        let weekly = state.entry("weekly").or_insert_with(|| json!({}));
        if weekly["week"].as_str() != Some(&monday) {
            *weekly = json!({"week":monday,"loginDays":[],"filled":0,"score":{},"boxes":{},"dream":{"curPos":0,"logs":[]},"dreamTimes":0,"spLuck":0,"spTimes":0});
        }
        if weekly["recruitScoreV2"] != true {
            if let Some(value) = weekly["score"].get("scorePoint1") {
                let n = value
                    .as_i64()
                    .ok_or(WriteError::Rejected)?
                    .checked_mul(10)
                    .ok_or(WriteError::Rejected)?;
                weekly["score"]["scorePoint1"] = json!(n);
            }
            weekly["recruitScoreV2"] = json!(true);
        }
        for name in NAMES {
            recruit_progress::prepare(&tx, &mut p, name, ws, we, now_ms)?;
        }
        for name in NAMES {
            let config: Option<String> = tx
                .query_row(
                    "SELECT data FROM ops_records WHERE key=?1",
                    [format!("activity:{name}")],
                    |r| r.get(0),
                )
                .optional()?;
            let config: Value = config
                .map(|v| serde_json::from_str(&v))
                .transpose()?
                .unwrap_or_else(|| json!({}));
            let (_, _, active) = recruit_progress::interval(&config, ws, we, now_ms)?;
            if active
                && p["privateActivities"]["weekly"]["score"][name]
                    .as_i64()
                    .unwrap_or(0)
                    > 0
            {
                recruit_progress::record(&tx, &mut p, name, ws, we, now_ms)?;
                migrated += 1;
            }
        }
        tx.execute(
            "UPDATE players SET data=?1 WHERE id=?2",
            params![serde_json::to_string(&p)?, id],
        )?;
    }
    tx.execute(
        "INSERT INTO ops_records(key,data,version,updated) VALUES(?1,?2,1,?3)",
        params![
            MARKER,
            json!({"migrated":migrated,"at":now_ms.div_euclid(1000)}).to_string(),
            now_ms.div_euclid(1000)
        ],
    )?;
    tx.commit()?;
    Ok(migrated)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn db() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch("CREATE TABLE players(id INTEGER PRIMARY KEY,data TEXT NOT NULL);CREATE TABLE ops_records(key TEXT PRIMARY KEY,data TEXT,version INTEGER,updated INTEGER);CREATE TABLE recruit_periods(name TEXT,period TEXT,end INTEGER,ranking TEXT,settled INTEGER DEFAULT 0,PRIMARY KEY(name,period));CREATE TABLE recruit_scores(name TEXT,period TEXT,player INTEGER,score INTEGER,PRIMARY KEY(name,period,player));").unwrap();
        c
    }
    fn player(id: i64, week: &str, score: i64, ban: bool) -> Value {
        json!({"id":id,"isBan":ban,"privateActivities":{"weekly":{"week":week,"score":{"scorePoint1":score},"boxes":{},"recruitScoreV2":false}}})
    }
    #[test]
    fn migration_is_once_only_and_excludes_old_week_and_banned_players() {
        let mut c = db();
        let now = 1704153600000i64; // 2024-01-02 in UTC+7
        for (id, p) in [
            (1, player(1, "2024-01-01", 7, false)),
            (2, player(2, "2023-12-25", 20, false)),
            (3, player(3, "2024-01-01", 90, true)),
        ] {
            c.execute(
                "INSERT INTO players VALUES(?1,?2)",
                params![id, p.to_string()],
            )
            .unwrap();
        }
        assert_eq!(backfill(&mut c, now).unwrap(), 1);
        assert_eq!(
            c.query_row("SELECT score FROM recruit_scores WHERE player=1", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            70
        );
        assert_eq!(
            c.query_row("SELECT count(*) FROM recruit_scores", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(backfill(&mut c, now).unwrap(), 0);
        let raw: String = c
            .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
            .unwrap();
        let p: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(p["privateActivities"]["weekly"]["score"]["scorePoint1"], 70);
    }
    #[test]
    fn malformed_profile_does_not_commit_partial_migration() {
        let mut c = db();
        let now = 1704153600000i64;
        c.execute(
            "INSERT INTO players VALUES(1,?1)",
            [player(1, "2024-01-01", 7, false).to_string()],
        )
        .unwrap();
        c.execute("INSERT INTO players VALUES(2,'not json')", [])
            .unwrap();
        assert!(backfill(&mut c, now).is_err());
        assert_eq!(
            c.query_row("SELECT count(*) FROM recruit_scores", [], |r| r
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            c.query_row(
                "SELECT count(*) FROM ops_records WHERE key=?1",
                [MARKER],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            0
        );
    }
    #[test]
    fn long_event_progress_survives_week_rollover_and_existing_marker_is_respected() {
        let mut c = db();
        let now = 1704153600000i64;
        let cfg = json!({"start":1703000000,"end":1705000000,"repeat":"none","enabled":true});
        c.execute(
            "INSERT INTO ops_records VALUES('activity:scorePoint2',?1,1,0)",
            [cfg.to_string()],
        )
        .unwrap();
        let mut p = player(1, "2023-12-25", 0, false);
        p["privateActivities"]["recruitProgress"] =
            json!({"scorePoint2":{"period":"1703000000","score":500,"boxes":{"100":true}}});
        c.execute("INSERT INTO players VALUES(1,?1)", [p.to_string()])
            .unwrap();
        assert_eq!(backfill(&mut c, now).unwrap(), 1);
        assert_eq!(
            c.query_row(
                "SELECT score FROM recruit_scores WHERE name='scorePoint2'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            500
        );
        let raw: String = c
            .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
            .unwrap();
        let saved: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(
            saved["privateActivities"]["weekly"]["boxes"]["scorePoint2"]["100"],
            true
        );
        assert_eq!(backfill(&mut c, now).unwrap(), 0);
    }
}
