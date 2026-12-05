use db2_protocol::combat_skill;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut draws = 0;
        let miss = combat_skill::is_miss_with(
            &x["attacker"],
            &x["defender"],
            &x["skill"],
            x["expectDodge"].as_f64().unwrap(),
            &mut || {
                draws += 1;
                x["random"].as_f64().unwrap()
            },
        )
        .unwrap();
        println!("{}", json!({"miss":miss,"draws":draws}));
    }
}
