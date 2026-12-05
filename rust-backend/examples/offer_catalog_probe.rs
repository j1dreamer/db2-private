use db2_protocol::offer_catalog;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let result = offer_catalog::resolve(&x["stored"], &x["events"], x["now"].as_i64().unwrap());
        println!(
            "{}",
            match result {
                Ok(v) => json!({"shops":v}),
                Err(e) => json!({"error":format!("{e:?}")}),
            }
        );
    }
}
