use db2_protocol::{
    combat_input::{validate_records, CombatInputs},
    inventory_grant::Entities,
};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let root = Path::new(&root);
    let e = Entities::load(root).unwrap();
    let c = CombatInputs::load(root).unwrap();
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let v = match x["mode"].as_str().unwrap() {
            "team" => c
                .build(
                    &e,
                    &x["player"],
                    &x["indices"],
                    &x["ships"],
                    x["now"].as_i64().unwrap(),
                )
                .map(|v| json!({"team":v})),
            "records" => validate_records(&x["records"]).map(|_| json!({"ok":true})),
            _ => unreachable!(),
        };
        println!("{}", v.unwrap_or(json!({"error":true})));
    }
}
