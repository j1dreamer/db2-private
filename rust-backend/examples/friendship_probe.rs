use db2_protocol::{
    inventory_grant::Entities,
    role_recalc::{learn_skills, Recalculator},
};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let path = Path::new(&root);
    let e = Entities::load(path).unwrap();
    let calc = Recalculator::load(path).unwrap();
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut p = x["player"].clone();
        let out = learn_skills(&e, &mut p["team"]["roles"]["1"])
            .and_then(|_| calc.friendships(&e, &mut p));
        println!(
            "{}",
            match out {
                Ok(()) => json!({"player":p}),
                Err(e) => json!({"error":format!("{e:?}")}),
            }
        );
    }
}
