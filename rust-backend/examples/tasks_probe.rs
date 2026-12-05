use db2_protocol::{inventory_grant::Entities, tasks::Tasks};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let path = Path::new(&root);
    let entities = Entities::load(path).unwrap();
    let tasks = Tasks::load(path).unwrap();
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut p = x["player"].clone();
        let counters: HashMap<String, i64> = serde_json::from_value(x["counters"].clone()).unwrap();
        let claims: HashSet<(i64, String)> = serde_json::from_value(x["claims"].clone()).unwrap();
        let result = tasks.refresh(
            &entities,
            &mut p,
            &counters,
            &claims,
            x["now"].as_i64().unwrap(),
        );
        println!(
            "{}",
            match result {
                Ok(v) => json!({"task":p["task"],"changed":v}),
                Err(e) => json!({"error":format!("{e:?}")}),
            }
        );
    }
}
