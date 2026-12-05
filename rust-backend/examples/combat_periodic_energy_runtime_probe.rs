use db2_protocol::combat_periodic_energy_runtime::PeriodicEnergyRuntime;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut c = x["entities"].as_array().unwrap().clone();
        let mut r = PeriodicEnergyRuntime::new(x["data"].clone(), json!(1), &c[1]).unwrap();
        let mut states = vec![json!(c)];
        for d in x["dt"].as_array().unwrap() {
            r.advance(&mut c, d.as_f64().unwrap(), false).unwrap();
            states.push(json!(c));
        }
        println!("{}", json!({"states":states}));
    }
}
