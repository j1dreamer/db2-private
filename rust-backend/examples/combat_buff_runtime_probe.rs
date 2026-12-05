use db2_protocol::combat_buff_runtime::BuffRuntime;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut b = BuffRuntime::new();
        let mut c = x["entities"].as_array().unwrap().clone();
        let rolls = x["rolls"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect::<Vec<_>>();
        b.activate(
            &mut c,
            1,
            2,
            x["defs"].as_array().unwrap().clone(),
            json!({"kindId":5}),
            json!(1),
            &rolls,
        )
        .unwrap();
        let mut states = vec![json!(c)];
        for dt in x["dt"].as_array().unwrap() {
            b.advance(&mut c, dt.as_f64().unwrap()).unwrap();
            states.push(json!(c));
        }
        println!("{}", json!({"states":states}));
    }
}
