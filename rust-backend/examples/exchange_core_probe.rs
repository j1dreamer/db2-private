use db2_protocol::{exchange_core, rewards::Rewards};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let path = std::env::args().nth(1).unwrap();
    let rewards = Rewards::load(Path::new(&path)).unwrap();
    for line in io::stdin().lock().lines() {
        let input: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut p = input["player"].clone();
        let result = exchange_core::buy(
            &rewards,
            &mut p,
            input["name"].as_str().unwrap(),
            &input["config"],
            input["id"].as_i64().unwrap(),
            input["now"].as_i64().unwrap(),
        );
        println!(
            "{}",
            match result {
                Ok(counts) => json!({"player":p,"result":counts}),
                Err(e) => json!({"player":p,"error":format!("{e:?}")}),
            }
        );
    }
}
