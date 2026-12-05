use db2_protocol::{inventory_grant::Entities, progression::InitialProgress};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let path = Path::new(&root);
    let e = Entities::load(path).unwrap();
    let prog = InitialProgress::load(path).unwrap();
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let result = prog.create(
            &e,
            &x["player"],
            x["kind"].as_i64().unwrap(),
            x["idx"].as_i64().unwrap(),
            x["star"].as_i64().unwrap(),
        );
        println!(
            "{}",
            match result {
                Ok(v) => json!({"role":v}),
                Err(e) => json!({"error":format!("{e:?}")}),
            }
        );
    }
}
