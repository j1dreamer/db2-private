use db2_protocol::exchange_catalog;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let input: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut player = input["player"].clone();
        let result = exchange_catalog::resolve(&input["edits"]).and_then(|c| {
            exchange_catalog::refresh(&mut player, &c, input["now"].as_i64().unwrap())
        });
        println!(
            "{}",
            match result {
                Ok(()) => json!({"player":player}),
                Err(e) => json!({"player":player,"error":format!("{e:?}")}),
            }
        );
    }
}
