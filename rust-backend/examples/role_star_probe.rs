use db2_protocol::{inventory_grant::Entities, role_star::RoleStar};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let path = Path::new(&root);
    let e = Entities::load(path).unwrap();
    let s = RoleStar::load(path).unwrap();
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut p = x["player"].clone();
        let out = s.apply(
            &e,
            &mut p,
            x["action"].as_str().unwrap(),
            x["args"].as_object().unwrap(),
            x["now"].as_i64().unwrap(),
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
