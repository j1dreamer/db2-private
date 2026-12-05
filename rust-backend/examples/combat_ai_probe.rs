use db2_protocol::combat_ai;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut c = x["character"].clone();
        let mut b = x["board"].clone();
        let out = combat_ai::decide(
            x["mode"].as_str().unwrap(),
            &mut c,
            &mut b,
            &x["target"],
            &x["outcome"],
            &x["nearest"],
            x["debugSkill"].as_i64().unwrap(),
            100.0,
        )
        .unwrap();
        println!(
            "{}",
            json!({"character":c,"board":b,"result":out["result"],"actions":out["actions"]})
        );
    }
}
