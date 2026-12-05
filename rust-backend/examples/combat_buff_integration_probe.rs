use db2_protocol::combat_buff_battle::BuffBattle;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut b = BuffBattle::new();
        let mut c = x["entities"].as_array().unwrap().clone();
        let rolls = x["rolls"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect::<Vec<_>>();
        let result = b
            .activate(
                &mut c,
                1,
                2,
                x["defs"].as_array().unwrap().clone(),
                json!({"kindId":5}),
                json!(1),
                &rolls,
            )
            .unwrap();
        if x["expire"] == true {
            for id in [1, 2] {
                for item in b.snapshot(id) {
                    b.expire(
                        &mut c,
                        id,
                        item["kind"].as_i64().unwrap(),
                        item["id"].as_u64().unwrap(),
                    )
                    .unwrap();
                }
            }
        }
        let snaps: Vec<Value> = [1, 2]
            .into_iter()
            .map(|id| json!([id, b.snapshot(id)]))
            .collect();
        println!(
            "{}",
            json!({"entities":c,"recipient":result["recipient"],"buffInfos":result["buffInfos"],"rollsUsed":result["rollsUsed"],"snapshots":snaps})
        );
    }
}
