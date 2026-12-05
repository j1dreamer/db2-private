use db2_protocol::{combat_input::CombatInputs, map_actions::MapActions, rewards::Rewards};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let root = Path::new(&root);
    let rewards = Rewards::load(root).unwrap();
    let actions = MapActions::load(root).unwrap();
    let combat = CombatInputs::load(root).unwrap();
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut p = x["player"].clone();
        let v = actions.finish_verified(
            &rewards,
            &combat,
            &mut p,
            x["args"].as_object().unwrap(),
            &x["run"],
            x["expires"].as_i64().unwrap(),
            x["now"].as_i64().unwrap(),
            &x["proof"],
        );
        println!(
            "{}",
            match v {
                Ok(result) => json!({"player":p,"result":result}),
                Err(_) => json!({"error":true,"player":p}),
            }
        );
    }
}
