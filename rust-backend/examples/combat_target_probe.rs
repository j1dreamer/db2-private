use db2_protocol::combat_target as t;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn ids(v: Vec<Value>) -> Vec<Value> {
    v.iter().map(|e| e["entityId"].clone()).collect()
}
fn id(v: Option<Value>) -> Value {
    v.map_or(Value::Null, |e| e["entityId"].clone())
}
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let e = &x["entities"];
        let o = &x["options"];
        let team = &o["teamId"];
        let skip = &x["skip"];
        let result = json!({"lookup":ids(t::lookup(e,&x["filter"]).unwrap()),"position":ids(t::by_position(e,o).unwrap()),"xrange":ids(t::by_xrange(e,&o["pos"],team,o["range"].as_f64().unwrap()).unwrap()),"estimate":id(t::estimate(e,team,x["mode"].as_str().unwrap(),"hp",skip,x["allow"].as_bool().unwrap()).unwrap()),"distance":id(t::distance_estimate(e,team,&o["pos"],skip,x["mode"].as_str().unwrap()).unwrap()),"random":id(t::random_target(e,team,x["index"].as_u64().unwrap() as usize).unwrap())});
        println!("{}", result);
    }
}
