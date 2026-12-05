use db2_protocol::combat_skill;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut skill = x["skill"].clone();
        let mut draws = 0usize;
        let result = combat_skill::targets_with(
            &mut skill,
            &x["actor"],
            &x["target"],
            &x["entities"],
            |n| {
                let v = (x["draw"].as_u64().unwrap() as usize + draws) % n;
                draws += 1;
                v
            },
        );
        println!(
            "{}",
            match result {
                Ok(v) =>
                    json!({"skill":skill,"targets":v.iter().map(|e|e["entityId"].clone()).collect::<Vec<_>>(),"draws":draws}),
                Err(_) => json!({"error":true}),
            }
        );
    }
}
