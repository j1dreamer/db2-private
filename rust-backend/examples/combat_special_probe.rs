use db2_protocol::combat_special;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut t = x["target"].clone();
        let mut a = x["attacker"].clone();
        let events =
            combat_special::apply(&mut t, &mut a, &x["data"], x["remove"] == true).unwrap();
        println!("{}", json!({"target":t,"attacker":a,"events":events}));
    }
}
