//! Differential-test helper. Reads one JSON case per line and returns its delta.
use serde_json::{Map, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.expect("read input");
        let v: Value = serde_json::from_str(&line).expect("parse case");
        let temp = v
            .get("temp")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_else(Map::new);
        let result = db2_protocol::state::delta(
            &v["before"],
            &v["after"],
            v["route"].as_str().expect("route"),
            temp,
        )
        .expect("delta");
        println!(
            "{}",
            serde_json::to_string(&result).expect("serialize delta")
        );
    }
}
