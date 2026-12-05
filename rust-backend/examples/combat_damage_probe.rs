use db2_protocol::combat_damage;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut c = x["character"].clone();
        let events = combat_damage::apply(
            &mut c,
            x["amount"].as_f64().unwrap(),
            x["show"] == true,
            x["word"] == true,
            &x["skill"],
            x["auto"] == true,
        )
        .unwrap();
        println!("{}", json!({"character":c,"events":events}));
    }
}
