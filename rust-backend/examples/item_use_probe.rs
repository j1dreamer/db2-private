use db2_protocol::{drops::DropTables, item_use::use_with, rewards::Rewards};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let path = Path::new(&root);
    let rewards = Rewards::load(path).unwrap();
    let drops = DropTables::load(path).unwrap();
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut p = x["player"].clone();
        let result = use_with(
            &rewards,
            &drops,
            &mut p,
            1,
            x["count"].as_i64().unwrap(),
            x["now"].as_i64().unwrap(),
            &mut |_| 0,
        );
        println!(
            "{}",
            match result {
                Ok(v) => json!({"player":p,"result":v}),
                Err(e) => json!({"player":p,"error":format!("{e:?}")}),
            }
        );
    }
}
