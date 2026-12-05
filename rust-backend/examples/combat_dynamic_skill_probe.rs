use db2_protocol::combat_dynamic_skill;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut a = x["attacker"].clone();
        let events =
            combat_dynamic_skill::prepare(&mut a, &x["resolved"], &x["data"], &x["skill"]).unwrap();
        if let Some(command) = events.first() {
            combat_dynamic_skill::finish(&mut a, &x["data"], &command[1], &x["result"]).unwrap();
        }
        println!("{}", json!({"attacker":a,"events":events}));
    }
}
