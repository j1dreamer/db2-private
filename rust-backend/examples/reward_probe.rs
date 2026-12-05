use db2_protocol::rewards::Rewards;
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let r = Rewards::load(Path::new(&root)).unwrap();
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut player = x["player"].clone();
        let result = r.grant(
            &mut player,
            x["rewards"].as_array().unwrap(),
            x["now"].as_i64().unwrap(),
        );
        println!(
            "{}",
            match result {
                Ok(v) => json!({"player":player,"result":v}),
                Err(e) => json!({"error":format!("{e:?}"),"player":player}),
            }
        );
    }
}
