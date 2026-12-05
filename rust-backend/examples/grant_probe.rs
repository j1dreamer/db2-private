use db2_protocol::inventory_grant::{insert, insert_with_random, Entities};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let entities = Entities::load(Path::new(&root)).unwrap();
    for line in io::stdin().lock().lines() {
        let req: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut p = req["player"].clone();
        let kind = req["kind"].as_i64().unwrap();
        let count = req["count"].as_i64().unwrap();
        let now = req["now"].as_i64().unwrap();
        let result = if let Some(draw) = req["drawIndex"].as_u64() {
            insert_with_random(
                &entities,
                &mut p,
                kind,
                count,
                &req["extra"],
                now,
                &mut |n| draw.min(n - 1),
            )
        } else if req["drawMode"].as_str() == Some("first") {
            insert_with_random(
                &entities,
                &mut p,
                kind,
                count,
                &req["extra"],
                now,
                &mut |_| 0,
            )
        } else if req["drawMode"].as_str() == Some("last") {
            insert_with_random(
                &entities,
                &mut p,
                kind,
                count,
                &req["extra"],
                now,
                &mut |n| n - 1,
            )
        } else {
            insert(&entities, &mut p, kind, count, &req["extra"], now)
        };
        println!(
            "{}",
            match result {
                Ok(()) => json!({"ok":p}),
                Err(e) => json!({"error":format!("{e:?}"),"player":p}),
            }
        );
    }
}
