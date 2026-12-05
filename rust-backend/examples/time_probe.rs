//! Offline compatibility test: one JSON case per input line.
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let mut v: Value = serde_json::from_str(&line.expect("input")).expect("case");
        let now = v["now"].as_i64().expect("now");
        let player = v.get_mut("player").expect("player");
        let changed = db2_protocol::state::refresh_time(player, now).expect("refresh");
        println!("{}", json!({"player":player,"changed":changed}));
    }
}
