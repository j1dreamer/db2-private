use db2_protocol::{player_ops::PlayerOps, rewards::Rewards};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let path = Path::new(&root);
    let r = Rewards::load(path).unwrap();
    let ops = PlayerOps::load(path).unwrap();
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut p = x["player"].clone();
        let draw = x["draw"].as_u64().unwrap();
        let out = ops.apply_with(
            &r,
            &mut p,
            x["action"].as_str().unwrap(),
            x["args"].as_object().unwrap(),
            &x["config"],
            x["now"].as_i64().unwrap(),
            &mut |n| draw.min(n - 1),
        );
        println!(
            "{}",
            match out {
                Ok(v) => json!({"player":p,"result":v}),
                Err(e) => json!({"player":p,"error":format!("{e:?}")}),
            }
        );
    }
}
