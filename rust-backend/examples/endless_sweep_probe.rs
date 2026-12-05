use db2_protocol::{endless::EndlessSweep, rewards::Rewards};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let path = Path::new(&root);
    let r = Rewards::load(path).unwrap();
    let c = EndlessSweep::load(path).unwrap();
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut p = x["player"].clone();
        let draw = x["draw"].as_u64().unwrap();
        let v = c.skip_with(&r, &mut p, x["now"].as_i64().unwrap(), &mut |n| draw % n);
        println!(
            "{}",
            match v {
                Ok(result) => json!({"player":p,"result":result}),
                Err(_) => json!({"error":true,"player":p}),
            }
        );
    }
}
