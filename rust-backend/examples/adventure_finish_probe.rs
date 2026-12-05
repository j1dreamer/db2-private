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
        let v = actions.prepare_finish(
            &rewards,
            &combat,
            &x["player"],
            x["args"].as_object().unwrap(),
            &x["run"],
            x["expires"].as_i64().unwrap(),
            x["now"].as_i64().unwrap(),
        );
        println!(
            "{}",
            v.map(|x| json!({"result":x}))
                .unwrap_or(json!({"error":true}))
        );
    }
}
