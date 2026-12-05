use db2_protocol::{friendship::Friendships, inventory_grant::Entities};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let path = Path::new(&root);
    let e = Entities::load(path).unwrap();
    let f = Friendships::load(path).unwrap();
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut p = x["player"].clone();
        let out = f.unlock(&e, &mut p, x["args"].as_object().unwrap());
        println!(
            "{}",
            match out {
                Ok(()) => json!({"player":p}),
                Err(_) => json!({"error":true,"player":p}),
            }
        );
    }
}
