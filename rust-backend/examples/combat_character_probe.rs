use db2_protocol::combat_character;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut c = x["character"].clone();
        let out = combat_character::apply(
            &mut c,
            x["op"].as_str().unwrap(),
            x["amount"].as_f64().unwrap(),
            x["show"].as_bool().unwrap(),
            x["word"].as_bool().unwrap(),
            x["auto"].as_bool().unwrap(),
        )
        .unwrap();
        println!(
            "{}",
            json!({"character":c,"result":out["result"],"actions":out["actions"]})
        );
    }
}
