//! Concurrent players cannot claim case-equivalent names simultaneously.
use db2_protocol::{rename, storage::ProfileStore};
use rusqlite::Connection;
use serde_json::json;
use std::sync::{Arc, Barrier};

#[test]
fn competing_renames_claim_the_name_once() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("players.sqlite3");
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE players(id INTEGER PRIMARY KEY,account INTEGER UNIQUE,data TEXT NOT NULL); CREATE TABLE audit(created INTEGER,action TEXT,detail TEXT); CREATE TABLE event_metrics(player INTEGER,metric TEXT,amount INTEGER,created INTEGER)").unwrap();
    for id in 1..=2 {
        let old = format!("account{id}");
        db.execute(
            "INSERT INTO players VALUES(?1,?1,?2)",
            rusqlite::params![
                id,
                json!({"id":id,"name":old,"userName":old,"gem":0,"costGem":0}).to_string()
            ],
        )
        .unwrap();
    }
    drop(db);
    let barrier = Arc::new(Barrier::new(2));
    let mut workers = Vec::new();
    for account in 1..=2 {
        let path = path.clone();
        let barrier = barrier.clone();
        workers.push(std::thread::spawn(move || {
            let mut db = ProfileStore::open(&path).unwrap();
            barrier.wait();
            let chosen = if account == 1 { "Straße" } else { "STRASSE" };
            db.mutate(account, 1_800_000_000, |tx, p| {
                rename::rename(tx, p, &json!(chosen), 1_800_000_000_000)
            })
            .is_ok()
        }));
    }
    assert_eq!(
        workers
            .into_iter()
            .map(|w| w.join().unwrap())
            .filter(|ok| *ok)
            .count(),
        1
    );
    let db = Connection::open(&path).unwrap();
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM audit WHERE action='rename'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
}
