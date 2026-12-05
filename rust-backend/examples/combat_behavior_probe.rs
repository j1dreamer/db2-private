use db2_protocol::combat_behavior::{Node, Policy, Status};
use serde_json::{json, Value};
use std::{
    cell::RefCell,
    collections::HashMap,
    io::{self, BufRead},
    rc::Rc,
};
fn node(v: &Value) -> Node {
    match v["type"].as_str().unwrap() {
        "leaf" => Node::Leaf(v["id"].as_str().unwrap().into()),
        "condition" => Node::Condition(v["id"].as_str().unwrap().into()),
        "sequence" => Node::sequence(v["children"].as_array().unwrap().iter().map(node).collect()),
        "select" => Node::select(v["children"].as_array().unwrap().iter().map(node).collect()),
        "parallel" => Node::parallel(
            v["children"].as_array().unwrap().iter().map(node).collect(),
            if v["policy"] == 1 {
                Policy::FailOnAll
            } else {
                Policy::FailOnOne
            },
        ),
        "loop" => Node::Loop {
            child: Box::new(node(&v["child"])),
            condition: v["id"].as_str().unwrap().into(),
        },
        _ => panic!(),
    }
}
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut tree = node(&x["tree"]);
        let leaves = x["leaves"].as_object().unwrap();
        let conditions = x["conditions"].as_object().unwrap();
        let calls = Rc::new(RefCell::new(Vec::new()));
        let mut lc: HashMap<String, usize> = HashMap::new();
        let mut cc: HashMap<String, usize> = HashMap::new();
        let ltrace = calls.clone();
        let ctrace = calls.clone();
        let mut leaf = |id: &str| {
            let a = leaves[id].as_array().unwrap();
            let i = lc.entry(id.into()).or_default();
            let v = a[*i % a.len()].as_i64().unwrap();
            *i += 1;
            ltrace.borrow_mut().push(json!(["leaf", id, v]));
            match v {
                0 => Status::Success,
                1 => Status::Fail,
                _ => Status::Wait,
            }
        };
        let mut cond = |id: &str| {
            let a = conditions[id].as_array().unwrap();
            let i = cc.entry(id.into()).or_default();
            let v = a[*i % a.len()].as_bool().unwrap();
            *i += 1;
            ctrace.borrow_mut().push(json!(["condition", id, v]));
            v
        };
        let mut out = Vec::new();
        for _ in 0..x["ticks"].as_u64().unwrap() {
            out.push(match tree.tick(&mut leaf, &mut cond) {
                Status::Success => 0,
                Status::Fail => 1,
                Status::Wait => 2,
            })
        }
        println!("{}", json!({"results":out,"calls":*calls.borrow()}));
    }
}
