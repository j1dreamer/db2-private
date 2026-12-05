//! Transaction and concurrency checks for limited gift codes.
use db2_protocol::{gift_code, rewards::Rewards, storage::ProfileStore};
use rusqlite::Connection;
use serde_json::json;
use std::{
    path::Path,
    sync::{Arc, Barrier},
};

#[test]
fn one_remaining_code_use_cannot_be_claimed_twice_concurrently() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("codes.sqlite3");
    let db = Connection::open(&path).unwrap();
    db.execute_batch("CREATE TABLE players(id INTEGER PRIMARY KEY,account INTEGER UNIQUE,data TEXT NOT NULL); CREATE TABLE giftcodes(code TEXT PRIMARY KEY,gem INTEGER NOT NULL,expires INTEGER NOT NULL,max_uses INTEGER NOT NULL); CREATE TABLE redemptions(code TEXT,player INTEGER,PRIMARY KEY(code,player)); CREATE TABLE ops_records(key TEXT PRIMARY KEY,data TEXT); CREATE TABLE audit(created INTEGER,action TEXT,detail TEXT); CREATE TABLE event_metrics(player INTEGER,metric TEXT,amount INTEGER,created INTEGER)").unwrap();
    for id in 1..=2 {
        db.execute(
            "INSERT INTO players VALUES(?1,?1,?2)",
            rusqlite::params![id, json!({"id":id,"gem":0}).to_string()],
        )
        .unwrap();
    }
    db.execute("INSERT INTO giftcodes VALUES('ONE',10,4102444800,1)", [])
        .unwrap();
    drop(db);
    let tables = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("tables");
    let rewards = Arc::new(Rewards::load(&tables).unwrap());
    let barrier = Arc::new(Barrier::new(2));
    let mut workers = Vec::new();
    for account in 1..=2 {
        let path = path.clone();
        let rewards = rewards.clone();
        let barrier = barrier.clone();
        workers.push(std::thread::spawn(move || {
            let mut db = ProfileStore::open(&path).unwrap();
            barrier.wait();
            db.mutate(account, 1_800_000_000, |tx, p| {
                gift_code::redeem(
                    tx,
                    &rewards,
                    p,
                    json!({"giftCode":"ONE"}).as_object().unwrap(),
                    1_800_000_000_000,
                )
            })
            .is_ok()
        }));
    }
    assert_eq!(
        workers
            .into_iter()
            .map(|w| w.join().unwrap())
            .filter(|won| *won)
            .count(),
        1
    );
    let db = Connection::open(&path).unwrap();
    assert_eq!(
        db.query_row("SELECT count(*) FROM redemptions", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
    let mut stmt = db.prepare("SELECT data FROM players").unwrap();
    let total: i64 = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .unwrap()
        .map(|v| {
            serde_json::from_str::<serde_json::Value>(&v.unwrap()).unwrap()["gem"]
                .as_i64()
                .unwrap()
        })
        .sum();
    assert_eq!(total, 10);
}
