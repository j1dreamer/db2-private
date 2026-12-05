use db2_protocol::combat_timer::ScheduledTimer;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut timer = ScheduledTimer::new(
            x["interval"].as_f64().unwrap(),
            x["repeat"].as_u64(),
            x["delay"].as_f64().unwrap(),
        )
        .unwrap();
        let mut fired = Vec::new();
        for dt in x["updates"].as_array().unwrap() {
            if let Some(v) = timer.update(dt.as_f64().unwrap()).unwrap() {
                fired.push(v)
            }
        }
        println!(
            "{}",
            json!({"fired":fired,"elapsed":timer.elapsed,"executed":timer.executed,"running":timer.running})
        );
    }
}
