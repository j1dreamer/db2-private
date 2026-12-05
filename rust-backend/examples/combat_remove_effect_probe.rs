use db2_protocol::combat_remove_effect::RemovalSequence;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut s = RemovalSequence::new(&x["data"]).unwrap();
        let mut q = Vec::new();
        while let Some(v) = s.next_query() {
            q.push(v)
        }
        println!("{}", json!({"queries":q}));
    }
}
