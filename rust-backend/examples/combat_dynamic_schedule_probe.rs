use db2_protocol::combat_dynamic_schedule::DynamicSchedule;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut attacker = x["attacker"].clone();
        let mut s = DynamicSchedule::new(&x["data"], &attacker).unwrap();
        let mut events = vec![json!(["timeout", s.delay_ms])];
        if x["fire"] == true {
            events.push(json!(["interval", s.timeout().unwrap()]));
            for _ in 0..x["ticks"].as_u64().unwrap() {
                if s.tick() {
                    events.push(json!(["effect"]))
                }
            }
        }
        if x["remove"] == true {
            events.push(json!(["clear"]));
            s.remove(&x["data"], &mut attacker).unwrap();
        }
        println!(
            "{}",
            json!({"attacker":attacker,"attackerId":s.attacker_id,"interval":s.interval_ms,"times":s.times,"events":events})
        );
    }
}
