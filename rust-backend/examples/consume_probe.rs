//! Offline compatibility test: one JSON inventory case per input line.
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let mut value: Value = serde_json::from_str(&line.expect("input")).expect("case");
        let kind = value["kind"].as_i64().expect("kind");
        let count = value["count"].as_i64().expect("count");
        let now = value["now"].as_i64().expect("now");
        let player = value.get_mut("player").expect("player");
        let result = db2_protocol::inventory::consume(player, kind, count, now);
        println!("{}", json!({"player":player,"ok":result.is_ok()}));
    }
}
