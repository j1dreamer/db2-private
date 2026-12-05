use db2_protocol::{offer_core, rewards::Rewards};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let path = std::env::args().nth(1).unwrap();
    let rewards = Rewards::load(Path::new(&path)).unwrap();
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut p = x["player"].clone();
        let now = x["now"].as_i64().unwrap();
        let result = if x["action"] == "free" {
            offer_core::claim_free(
                &rewards,
                &mut p,
                &x["shop"],
                x["index"].as_u64().unwrap() as usize,
                now,
            )
        } else {
            offer_core::buy(
                &rewards,
                &mut p,
                &x["shop"],
                x["action"].as_str().unwrap(),
                x["args"].as_object().unwrap(),
                now,
            )
        };
        println!(
            "{}",
            match result {
                Ok(v) => json!({"player":p,"result":v}),
                Err(e) => json!({"player":p,"error":format!("{e:?}")}),
            }
        );
    }
}
