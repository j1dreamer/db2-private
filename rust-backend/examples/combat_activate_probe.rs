use db2_protocol::combat_activate;
use serde_json::Value;
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let rolls = x["rolls"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x.as_f64().unwrap())
            .collect::<Vec<_>>();
        let result = combat_activate::plan(
            &x["target"],
            &x["attacker"],
            x["definitions"].as_array().unwrap(),
            &x["skill"],
            &x["level"],
            x["nextId"].as_u64().unwrap(),
            &rolls,
        )
        .unwrap();
        println!("{}", result);
    }
}
