use db2_protocol::{artifact_upgrade::upgrade_with, inventory_grant::Entities};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let e = Entities::load(Path::new(&root)).unwrap();
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut p = x["player"].clone();
        let draw = x["draw"].as_u64().unwrap();
        let r = upgrade_with(
            &e,
            &mut p,
            1,
            x["typ"].as_str().unwrap(),
            x["increase"].as_bool().unwrap(),
            x["now"].as_i64().unwrap(),
            &mut |n| draw.min(n - 1),
        );
        println!(
            "{}",
            match r {
                Ok(v) => json!({"player":p,"result":v}),
                Err(e) => json!({"player":p,"error":format!("{e:?}")}),
            }
        );
    }
}
