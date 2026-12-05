use db2_protocol::drops::{description, random_description_with, DropTables};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let tables = DropTables::load(Path::new(&root)).unwrap();
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let index = x["draw"].as_u64().unwrap_or(0);
        let result = match x["action"].as_str().unwrap() {
            "draw" => tables.draw_with(x["class"].as_i64().unwrap(), &mut |n| index.min(n - 1)),
            "random" => {
                random_description_with(x["text"].as_str().unwrap(), &mut |n| index.min(n - 1))
            }
            "description" => description(&x["text"]),
            _ => panic!(),
        };
        println!(
            "{}",
            match result {
                Ok(v) => json!({"ok":v}),
                Err(_) => json!({"error":true}),
            }
        );
    }
}
