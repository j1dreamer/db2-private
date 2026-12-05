use db2_protocol::exchange_catalog;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let input: Value = serde_json::from_str(&line.unwrap()).unwrap();
        println!(
            "{}",
            match exchange_catalog::resolve(&input) {
                Ok(v) => v,
                Err(e) => json!({"error":format!("{e:?}")}),
            }
        );
    }
}
