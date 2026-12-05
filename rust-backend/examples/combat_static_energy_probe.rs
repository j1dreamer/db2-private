use db2_protocol::combat_static_energy::EnergyEffect;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut c = x["character"].clone();
        let mut events = Vec::new();
        let effect = EnergyEffect::apply(
            &mut c,
            &x["data"],
            x["auto"].as_bool().unwrap(),
            &mut events,
        )
        .unwrap();
        let used = json!({"character":c,"value":effect.value,"events":events});
        if x["remove"] == true {
            effect.remove(&mut c).unwrap()
        }
        println!("{}", json!({"used":used,"character":c,"events":events}));
    }
}
