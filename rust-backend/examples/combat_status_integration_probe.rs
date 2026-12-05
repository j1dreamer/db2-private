use db2_protocol::combat_status_activation::StatusBattle;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut b = StatusBattle::new();
        let mut entities = x["entities"].as_array().unwrap().clone();
        let rolls = x["rolls"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect::<Vec<_>>();
        let result = b
            .activate(
                &mut entities,
                1,
                2,
                x["defs"].as_array().unwrap().clone(),
                json!({"kindId":5}),
                json!(1),
                &rolls,
            )
            .unwrap();
        b.remove_statuses(&mut entities, 1, &x["remove"]).unwrap();
        let mut snapshots = Vec::new();
        for id in [1, 2] {
            let entries = b.snapshot(id).unwrap_or(json!([]));
            for entry in entries.as_array().unwrap() {
                snapshots.push(json!([id, entry["id"], entry["effect"], entry["status"]]));
            }
        }
        println!(
            "{}",
            json!({"entities":entities,"recipient":result["recipient"],"buffInfos":result["buffInfos"],"rollsUsed":result["rollsUsed"],"snapshots":snapshots})
        );
    }
}
