use db2_protocol::combat_buff_runtime::BuffRuntime;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut c = x["entities"].as_array().unwrap().clone();
        let mut b = BuffRuntime::new();
        for op in x["ops"].as_array().unwrap() {
            if op["type"] == 3 {
                b.add_periodic(&c, 1, 2, op.clone()).unwrap();
            } else {
                b.activate(&mut c, 1, 2, vec![op.clone()], json!({}), json!(1), &[])
                    .unwrap();
            }
        }
        let mut states = vec![json!(c)];
        for (i, dt) in x["dt"].as_array().unwrap().iter().enumerate() {
            if x["split"].as_u64() == Some(i as u64) {
                b.add_periodic(&c, 1, 2, x["after"].clone()).unwrap();
            }
            b.advance(&mut c, dt.as_f64().unwrap()).unwrap();
            states.push(json!(c));
        }
        println!("{}", json!({"states":states}));
    }
}
