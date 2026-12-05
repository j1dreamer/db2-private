use db2_protocol::combat_helper;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let c = &x["character"];
        let d = &x["data"];
        let commands = combat_helper::plan(c, d, x["resolved"].as_array().unwrap()).unwrap();
        let request = if d["effect"] == "helperTeam" {
            combat_helper::target_request(c, d).unwrap()
        } else {
            Value::Null
        };
        println!("{}", json!({"commands":commands,"request":request}));
    }
}
