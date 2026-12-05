use db2_protocol::combat_dynamic;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut target = x["target"].clone();
        let mut draws = 0usize;
        let values = x["randoms"].as_array().unwrap();
        let v = combat_dynamic::damage_tick_with(
            &mut target,
            &x["attacker"],
            &x["buff"],
            x["battle"].as_str().unwrap(),
            &mut || {
                let v = values[draws].as_f64().unwrap();
                draws += 1;
                v
            },
        )
        .unwrap();
        println!(
            "{}",
            json!({"target":target,"commands":v["commands"],"draws":draws})
        );
    }
}
