use db2_protocol::combat_rng::BattleRng;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let seed = x["seed"].as_u64().unwrap() as u32;
        let n = x["count"].as_u64().unwrap() as usize;
        let mut rng = BattleRng::new(seed).unwrap();
        let values = (0..n).map(|_| rng.rand31()).collect::<Vec<_>>();
        println!("{}", json!(values));
    }
}
