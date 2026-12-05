use db2_protocol::combat_actions::ActionManager;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut m = ActionManager::new(x["limit"].as_u64().unwrap() as usize);
        let mut results = Vec::new();
        let mut calls = Vec::new();
        for op in x["ops"].as_array().unwrap() {
            match op["type"].as_str().unwrap() {
                "add" => results.push(json!(m.add(op["action"].clone()).unwrap())),
                "abort" => results.push(json!(m
                    .abort(
                        op["kind"].as_str().unwrap(),
                        &op["id"].to_string(),
                        op["force"].as_bool().unwrap()
                    )
                    .unwrap())),
                "abortAll" => {
                    m.abort_all(&op["id"].to_string()).unwrap();
                    results.push(Value::Null)
                }
                "update" => {
                    m.update(op["dt"].as_f64().unwrap(), |a, dt| {
                        calls.push(json!([a["serial"], dt]));
                        let count = a["updates"].as_i64().unwrap() + 1;
                        a["updates"] = json!(count);
                        if count >= a["finishAt"].as_i64().unwrap() {
                            a["finished"] = json!(true)
                        }
                    })
                    .unwrap();
                    results.push(Value::Null)
                }
                _ => panic!(),
            }
        }
        println!(
            "{}",
            json!({"results":results,"calls":calls,"state":m.snapshot().unwrap()})
        );
    }
}
