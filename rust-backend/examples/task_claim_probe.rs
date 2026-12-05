use db2_protocol::{rewards::Rewards, task_claim::Claims, tasks::Tasks};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let path = Path::new(&root);
    let tasks = Tasks::load(path).unwrap();
    let claims = Claims::load(path).unwrap();
    let rewards = Rewards::load(path).unwrap();
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch("CREATE TABLE task_counters(player INTEGER,name TEXT,period TEXT,value INTEGER);CREATE TABLE task_claims(player INTEGER,task INTEGER,period TEXT,PRIMARY KEY(player,task,period));CREATE TABLE ops_records(key TEXT PRIMARY KEY,data TEXT,version INTEGER,updated INTEGER);CREATE TABLE audit(id INTEGER PRIMARY KEY,created INTEGER,action TEXT,detail TEXT);").unwrap();
        let day = x["player"]["privateDay"].as_str().unwrap();
        for (k, v) in x["counters"].as_object().unwrap() {
            db.execute(
                "INSERT INTO task_counters VALUES(1,?1,?2,?3)",
                rusqlite::params![
                    k,
                    if k.starts_with("daily") { day } else { "*" },
                    v.as_i64().unwrap()
                ],
            )
            .unwrap();
        }
        for c in x["claims"].as_array().unwrap() {
            db.execute(
                "INSERT INTO task_claims VALUES(1,?1,?2)",
                rusqlite::params![c[0].as_i64().unwrap(), c[1].as_str().unwrap()],
            )
            .unwrap();
        }
        if let Some(v) = x.get("custom") {
            db.execute(
                "INSERT INTO ops_records VALUES('economy:dailyActiveRewards',?1,1,0)",
                [v.to_string()],
            )
            .unwrap();
        }
        let mut p = x["player"].clone();
        let tx = db.transaction().unwrap();
        let result = claims.handle(
            &tx,
            &tasks,
            &rewards,
            &mut p,
            x["route"].as_str().unwrap(),
            x["args"].as_object().unwrap(),
            x["now"].as_i64().unwrap(),
        );
        match result {
            Ok(v) => {
                tx.commit().unwrap();
                println!("{}", json!({"player":p,"result":v}));
            }
            Err(e) => {
                drop(tx);
                println!("{}", json!({"player":p,"error":format!("{e:?}")}));
            }
        }
    }
}
