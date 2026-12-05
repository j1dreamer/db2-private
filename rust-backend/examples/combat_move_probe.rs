use db2_protocol::{combat_formula::Point, combat_move::Movement};
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let path = x["path"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| Point {
                x: p["x"].as_f64().unwrap(),
                y: p["y"].as_f64().unwrap(),
            })
            .collect();
        let mut m = Movement::new(path, x["speed"].as_f64().unwrap()).unwrap();
        let mut frames = Vec::new();
        for dt in x["steps"].as_array().unwrap() {
            if m.finished {
                break;
            }
            let stop = m.update(dt.as_f64().unwrap()).unwrap();
            frames.push(json!({"x":m.position.x,"y":m.position.y,"index":m.index,"finished":m.finished,"stop":stop}));
        }
        println!("{}", json!(frames));
    }
}
