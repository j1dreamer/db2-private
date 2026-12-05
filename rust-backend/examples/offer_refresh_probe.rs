use db2_protocol::{offer_catalog, rewards::Rewards};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let rewards = Rewards::load(Path::new(&root)).unwrap();
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut p = x["player"].clone();
        let result = offer_catalog::refresh(
            &mut p,
            x["shops"].as_array().unwrap(),
            &rewards,
            x["now"].as_i64().unwrap(),
        );
        println!(
            "{}",
            match result {
                Ok(()) => json!({"player":p}),
                Err(e) => json!({"player":p,"error":format!("{e:?}")}),
            }
        );
    }
}
