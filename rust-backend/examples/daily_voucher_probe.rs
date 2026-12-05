use db2_protocol::{daily_vouchers, inventory_grant::Entities};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let entities = Entities::load(Path::new(&root)).unwrap();
    for line in io::stdin().lock().lines() {
        let input: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut player = input["player"].clone();
        let now = input["now"].as_i64().unwrap();
        let result = daily_vouchers::refresh(&entities, &mut player, now);
        println!(
            "{}",
            match result {
                Ok(added) => json!({"player":player,"added":added}),
                Err(e) => json!({"player":player,"error":format!("{e:?}")}),
            }
        );
    }
}
