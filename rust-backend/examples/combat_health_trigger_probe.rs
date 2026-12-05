use db2_protocol::combat_health_trigger::HealthTrigger;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut t = HealthTrigger::new(x["data"].clone(), x["maxHp"].as_f64().unwrap()).unwrap();
        let roll = x["roll"].as_f64();
        let mut events = t.initial(x["hpPct"].as_f64().unwrap(), roll).unwrap();
        for c in x["changes"].as_array().unwrap() {
            events.extend(
                t.changed(
                    c["delta"].as_f64().unwrap(),
                    c["hpPct"].as_f64().unwrap(),
                    roll,
                )
                .unwrap(),
            );
        }
        println!(
            "{}",
            json!({"events":events,"installed":t.installed,"costHp":t.cost_hp})
        );
    }
}
