use db2_protocol::combat_skill;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut skill = x["skill"].clone();
        let mut actor = x["actor"].clone();
        let mut draws = 0;
        let result = if x["mode"] == "judge" {
            combat_skill::judge(&mut skill, &actor, &x["target"], &x["context"]).unwrap()
        } else {
            combat_skill::shake(&mut skill, &mut actor, &mut || {
                draws += 1;
                x["random"].as_f64().unwrap()
            })
            .unwrap()
        };
        println!(
            "{}",
            json!({"skill":skill,"actor":actor,"result":result["result"],"commands":result["commands"],"draws":draws})
        );
    }
}
