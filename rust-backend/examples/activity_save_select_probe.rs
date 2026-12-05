use db2_protocol::{activity_config, activity_save_select};
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let input: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let mut p = input["player"].clone();
        let now = input["now"].as_i64().unwrap();
        let result = activity_save_select::refresh(&mut p, now)
            .map_err(|_| ())
            .and_then(|_| {
                for name in [
                    "saveGemUpgradeLevel",
                    "saveGemUpgradeLevelFree",
                    "privateSelect",
                ] {
                    activity_config::apply_save(&mut p, &input["configs"][name], now, name)
                        .map_err(|_| ())?;
                }
                Ok(())
            });
        println!(
            "{}",
            match result {
                Ok(()) => json!({"player":p}),
                Err(()) => json!({"error":"invalid"}),
            }
        );
    }
}
