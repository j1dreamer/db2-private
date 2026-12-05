use db2_protocol::catalog::{character, table};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let roles = table(Path::new(&root), "role").unwrap();
    let exp = table(Path::new(&root), "experience").unwrap();
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let input: serde_json::Value = serde_json::from_str(&line).unwrap();
        let result = character(
            &roles,
            &exp,
            input["kind"].as_i64().unwrap(),
            input["idx"].as_i64().unwrap(),
            input["star"].as_i64().unwrap(),
        )
        .unwrap();
        println!("{}", result);
    }
}
