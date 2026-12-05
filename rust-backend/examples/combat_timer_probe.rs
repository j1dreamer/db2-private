use db2_protocol::combat_timer::BattleTimer;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut timer = BattleTimer::new(x["delay"].as_f64().unwrap()).unwrap();
        let mut manual = x["manual"].as_object().unwrap().clone();
        let mut pending = Vec::new();
        let mut events = Vec::new();
        for op in x["ops"].as_array().unwrap() {
            pending.extend(op["pending"].as_array().unwrap().iter().cloned());
            timer
                .tick(
                    op["ms"].as_f64().unwrap(),
                    x["debug"].as_bool().unwrap(),
                    x["instant"].as_bool().unwrap(),
                    x["battle"].as_str().unwrap(),
                    &mut manual,
                    &mut pending,
                    x["closeAt"].as_u64(),
                    &mut events,
                )
                .unwrap();
        }
        println!(
            "{}",
            json!({"ticks":timer.tick_number,"total":timer.total_dt,"running":timer.running,"manual":manual,"pending":pending,"events":events})
        );
    }
}
