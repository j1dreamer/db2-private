use db2_protocol::combat_static::StaticEffect;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut c = x["character"].clone();
        let mut events = Vec::new();
        let effect =
            StaticEffect::apply(&mut c, &x["attacker"], &x["data"], 1, &mut events).unwrap();
        let used = json!({"character":c,"data":effect.data,"status":effect.status,"growth":effect.growth(),"events":events});
        if x["remove"] == true {
            effect.remove(&mut c, &mut events).unwrap()
        }
        println!("{}", json!({"used":used,"character":c,"events":events}));
    }
}
