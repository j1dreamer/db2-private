use db2_protocol::goods_catalog;
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut p = x["player"].clone();
        let now = x["now"].as_i64().unwrap();
        let result = goods_catalog::resolve(&x["edits"], &x["dream"], now).and_then(|offers| {
            goods_catalog::refresh(&mut p, &offers, now)?;
            Ok(offers)
        });
        println!(
            "{}",
            match result {
                Ok(offers) => json!({"player":p,"offers":offers}),
                Err(e) => json!({"player":p,"error":format!("{e:?}")}),
            }
        );
    }
}
