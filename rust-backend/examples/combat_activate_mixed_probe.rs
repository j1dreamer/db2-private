use db2_protocol::combat_buff_runtime::BuffRuntime;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut c = x["entities"].as_array().unwrap().clone();
        let mut b = BuffRuntime::new();
        b.set_auto(x["auto"] == true);
        let rolls = x["rolls"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect::<Vec<_>>();
        let out = b
            .activate_mixed(
                &mut c,
                1,
                2,
                x["defs"].as_array().unwrap().clone(),
                json!({}),
                json!(1),
                &rolls,
            )
            .unwrap();
        let mut states = vec![json!(c)];
        let mut queued = Vec::new();
        for dt in x["dt"].as_array().unwrap() {
            for ev in b.advance(&mut c, dt.as_f64().unwrap()).unwrap() {
                if ev[0] == "periodicAction" && ev[2][0] == "queueSkill" {
                    queued.push(json!([ev[2][1], ev[2][2]]));
                }
            }
            states.push(json!(c));
        }
        println!(
            "{}",
            json!({"states":states,"queued":queued,"recipient":out["recipient"],"buffInfos":out["buffInfos"],"rollsUsed":out["rollsUsed"]})
        );
    }
}
