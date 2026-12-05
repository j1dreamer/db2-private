use db2_protocol::{
    boxes::{honour, open_all_with},
    rewards::Rewards,
};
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
        let mut p = x["player"].clone();
        let now = x["now"].as_i64().unwrap();
        let result = if x["action"] == "all" {
            open_all_with(&r, &mut p, now, &mut |_| 0)
        } else {
            honour(&r, &mut p, x["level"].as_i64().unwrap(), now)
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
