use db2_protocol::map_rewards::MapRewards;
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let c = MapRewards::load(Path::new(&root)).unwrap();
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let draw = x["draw"].as_u64().unwrap();
        let v = c.plan_with(&x["map"], &mut |n| draw % n);
        println!(
            "{}",
            v.map(|x| json!({"rewards":x}))
                .unwrap_or(json!({"error":true}))
        );
    }
}
