use db2_protocol::{activity_config, activity_vip};
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let input: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut player = input["player"].clone();
        let result = activity_vip::refresh(&mut player)
            .map_err(|_| ())
            .and_then(|_| {
                activity_config::apply_vip(
                    &mut player,
                    &input["config"],
                    input["now"].as_i64().unwrap(),
                )
                .map_err(|_| ())
            });
        println!(
            "{}",
            match result {
                Ok(()) => json!({"player":player}),
                Err(()) => json!({"error":"invalid"}),
            }
        );
    }
}
