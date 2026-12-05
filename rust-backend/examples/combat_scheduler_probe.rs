use db2_protocol::combat_scheduler::CombatScheduler;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut s = CombatScheduler::new();
        for t in x["timers"].as_array().unwrap() {
            s.schedule(t["interval"].as_f64().unwrap(), t["repeat"] == true)
                .unwrap();
        }
        let mut triggered = HashSet::new();
        let mut events = Vec::new();
        let mut states = Vec::new();
        for dt in x["dt"].as_array().unwrap() {
            s.update(dt.as_f64().unwrap(), |s, id| {
                events.push(id);
                if triggered.insert(id) {
                    let rule = &x["rules"][id.to_string()];
                    if let Some(ids) = rule["cancel"].as_array() {
                        for id in ids {
                            s.cancel(id.as_u64().unwrap());
                        }
                    }
                    if let Some(spawn) = rule.get("spawn") {
                        s.schedule(spawn["interval"].as_f64().unwrap(), spawn["repeat"] == true)?;
                    }
                }
                Ok(())
            })
            .unwrap();
            states.push(json!(s.active_ids()));
        }
        println!("{}", json!({"events":events,"states":states}));
    }
}
