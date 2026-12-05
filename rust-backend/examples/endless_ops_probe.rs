use db2_protocol::{combat_input::CombatInputs, endless, rewards::Rewards};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let rewards = Rewards::load(Path::new(&root)).unwrap();
    let combat = CombatInputs::load(Path::new(&root)).unwrap();
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut p = x["player"].clone();
        let out = endless::apply(
            &rewards,
            &combat,
            &mut p,
            x["action"].as_str().unwrap(),
            x["args"].as_object().unwrap(),
            x["now"].as_i64().unwrap(),
        );
        println!(
            "{}",
            match out {
                Ok(()) => json!({"player":p}),
                Err(_) => json!({"error":true,"player":p}),
            }
        );
    }
}
