use db2_protocol::{inventory_grant::Entities, stage_rules::StageRules};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let root = Path::new(&root);
    let e = Entities::load(root).unwrap();
    let c = StageRules::load(root).unwrap();
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let sid = x["smapId"].as_i64().unwrap();
        let p = &x["player"];
        let v = c
            .check(&e, p, sid, x["now"].as_i64().unwrap())
            .and_then(|_| c.limit(p, sid))
            .map(|(limit, used)| json!({"limit":limit,"used":used}))
            .unwrap_or(json!({"error":true}));
        println!("{}", v);
    }
}
