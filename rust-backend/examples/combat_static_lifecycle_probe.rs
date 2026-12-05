use db2_protocol::combat_static_lifecycle::StaticEffects;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut c = x["character"].clone();
        let mut state = StaticEffects::new();
        let mut events = Vec::new();
        let mut id = 1;
        for op in x["ops"].as_array().unwrap() {
            let ev = match op["type"].as_str().unwrap() {
                "apply" => {
                    let ev = state
                        .apply(&mut c, &x["attacker"], &op["data"], id)
                        .unwrap();
                    id += 1;
                    ev
                }
                "clear" => state.clear(&mut c, op["id"].as_u64().unwrap()).unwrap(),
                "expire" => state.expire(&mut c, op["id"].as_u64().unwrap()).unwrap(),
                _ => panic!(),
            };
            events.extend(ev);
        }
        println!(
            "{}",
            json!({"character":c,"buffs":state.snapshot(),"events":events})
        );
    }
}
