use db2_protocol::combat_ai_manager::AiManager;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut manager = AiManager::default();
        let mut orders = Vec::new();
        for op in x["ops"].as_array().unwrap() {
            match op["type"].as_str().unwrap() {
                "add" => {
                    for c in op["characters"].as_array().unwrap() {
                        manager
                            .add(c.clone(), c["hasAction"].as_bool().unwrap())
                            .unwrap()
                    }
                }
                "remove" => manager.remove(&op["id"]).unwrap(),
                "speed" => manager
                    .update_speed(&op["id"], op["speed"].as_f64().unwrap())
                    .unwrap(),
                "update" => orders.push(manager.order().unwrap()),
                _ => panic!(),
            }
        }
        println!("{}", json!({"orders":orders,"groups":manager.snapshot()}));
    }
}
