use db2_protocol::{
    boxes::{open_with, select, Choice},
    rewards::Rewards,
};
use serde_json::{json, Value};
use std::{
    io::{self, BufRead},
    path::Path,
};
fn main() {
    let root = std::env::args().nth(1).unwrap();
    let r = Rewards::load(Path::new(&root)).unwrap();
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut p = x["player"].clone();
        let index = x["index"].as_i64().unwrap();
        let count = x["count"].as_i64().unwrap();
        let now = x["now"].as_i64().unwrap();
        let result = match x["mode"].as_str().unwrap() {
            "open" => open_with(&r, &mut p, index, count, now, &mut |_| 0),
            "indices" => select(
                &r,
                &mut p,
                index,
                count,
                Choice::Indices(
                    x["choices"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|i| i.as_u64().unwrap() as usize)
                        .collect(),
                ),
                Some(16),
                now,
            ),
            "counts" => select(
                &r,
                &mut p,
                index,
                count,
                Choice::Counts(
                    x["choices"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|i| (i[0].as_u64().unwrap() as usize, i[1].as_i64().unwrap()))
                        .collect(),
                ),
                Some(16),
                now,
            ),
            _ => panic!(),
        };
        println!(
            "{}",
            match result {
                Ok(v) => json!({"player":p,"result":v}),
                Err(e) => json!({"player":p,"error":format!("{e:?}")}),
            }
        );
    }
}
