use db2_protocol::inventory_grant::{insert, Entities};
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
        let result = insert(
            &entities,
            &mut p,
            req["kind"].as_i64().unwrap(),
            req["count"].as_i64().unwrap(),
            &req["extra"],
            req["now"].as_i64().unwrap(),
        );
        println!(
            "{}",
            match result {
                Ok(()) => json!({"ok":p}),
                Err(e) => json!({"error":format!("{e:?}"),"player":p}),
            }
        );
    }
}
