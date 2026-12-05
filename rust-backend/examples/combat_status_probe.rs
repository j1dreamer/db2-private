use db2_protocol::combat_status::StatusEffects;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut c = x["character"].clone();
        let mut effects = StatusEffects::default();
        let mut events = Vec::new();
        let mut ids = Vec::new();
        for op in x["ops"].as_array().unwrap() {
            match op["type"].as_str().unwrap() {
                "apply" => ids.push(effects.apply(&mut c, &op["data"], &mut events).unwrap()),
                "clear" => effects
                    .clear(&mut c, op["id"].as_u64().unwrap(), &mut events)
                    .unwrap(),
                "expire" => effects
                    .expire(&mut c, op["id"].as_u64().unwrap(), &mut events)
                    .unwrap(),
                _ => panic!(),
            }
        }
        println!(
            "{}",
            json!({"character":c,"buffs":effects.snapshot(),"events":events,"ids":ids})
        );
    }
}
