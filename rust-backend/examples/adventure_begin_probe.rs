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
        let draw = x["draw"].as_u64().unwrap();
        let v = actions.begin_with(
            &rewards,
            &combat,
            &mut p,
            x["args"].as_object().unwrap(),
            x.get("prior").filter(|v| !v.is_null()),
            x["now"].as_i64().unwrap(),
            &mut |n| draw % n,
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
