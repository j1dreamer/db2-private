//! Transactional catch-up rules for daily activity and weekly login.
use chrono::{TimeZone, Utc};
use db2_protocol::{activity_task_claim, storage::ProfileStore};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::Path;

fn run(path: &Path, action: &str, args: Value, now: i64) -> bool {
    let mut db = ProfileStore::open(path).unwrap();
    db.mutate(1, now / 1000, |tx, p| {
        activity_task_claim::refresh(tx, p, now)?;
        activity_task_claim::control(tx, p, action, args.as_object().unwrap(), now)
    })
    .is_ok()
}

fn player(path: &Path) -> Value {
    let db = Connection::open(path).unwrap();
    let raw: String = db
        .query_row("SELECT data FROM players WHERE id=1", [], |r| r.get(0))
        .unwrap();
    serde_json::from_str(&raw).unwrap()
}

#[test]
fn catch_up_costs_and_weekly_deadline_are_enforced_atomically() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fill.sqlite3");
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE players(id INTEGER PRIMARY KEY,account INTEGER UNIQUE,data TEXT NOT NULL);CREATE TABLE ops_records(key TEXT PRIMARY KEY,data TEXT);CREATE TABLE audit(created INTEGER,action TEXT,detail TEXT);CREATE TABLE event_metrics(player INTEGER,metric TEXT,amount INTEGER,created INTEGER)").unwrap();
    let p = json!({"id":1,"level":100,"gem":1000,"costGem":0,"vip":{"level":0},"task":{"dailyActivePoint":40},"buyGoodsTimesMap":{},"activity":{"map":{}},"extra":{}});
    db.execute("INSERT INTO players VALUES(1,1,?1)", [p.to_string()])
        .unwrap();
    drop(db);
    let tue = Utc
        .with_ymd_and_hms(2027, 1, 12, 0, 0, 0)
        .unwrap()
        .timestamp_millis();
    assert!(!run(
        &path,
        "fillTaskActive",
        json!({"activityName":"task_active","oneCostGem":3}),
        tue
    ));
    assert_eq!(player(&path)["gem"], 1000);
    assert!(run(
        &path,
        "fillTaskActive",
        json!({"activityName":"task_active","oneCostGem":2}),
        tue
    ));
    let p = player(&path);
    assert_eq!(p["gem"], 880);
    assert_eq!(p["privateActivities"]["daily"]["filled"], 60);
    assert_eq!(
        p["activity"]["map"]["task_active"]["reachMap"]["taskActivePoint"],
        100
    );
    assert!(run(
        &path,
        "fillTaskActive",
        json!({"activityName":"task_active"}),
        tue
    ));
    assert_eq!(player(&path)["gem"], 880);
    assert!(!run(
        &path,
        "fillLoginTopUp",
        json!({"activityName":"privateLogin"}),
        tue
    ));
    assert_eq!(player(&path)["gem"], 880);
    let sat = tue + 4 * 86_400_000;
    assert!(run(
        &path,
        "fillLoginTopUp",
        json!({"activityName":"privateLogin"}),
        sat
    ));
    let p = player(&path);
    assert_eq!(p["gem"], 630);
    assert_eq!(p["privateActivities"]["weekly"]["filled"], 5);
    assert_eq!(
        p["activity"]["map"]["privateLogin"]["reachMap"]["loginDays2"],
        7
    );
    assert!(run(
        &path,
        "fillLoginTopUp",
        json!({"activityName":"privateLogin"}),
        sat
    ));
    assert_eq!(player(&path)["gem"], 630);
}
