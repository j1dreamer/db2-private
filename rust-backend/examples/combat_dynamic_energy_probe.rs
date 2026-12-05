use db2_protocol::combat_dynamic_energy;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let commands =
            combat_dynamic_energy::tick(&x["target"], x["team"].as_array().unwrap(), &x["data"])
                .unwrap();
        println!("{}", json!({"commands":commands}));
    }
}
