use db2_protocol::combat_formula::{self, Point};
use serde_json::{json, Value};
use std::io::{self, BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let x: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let v = if x["mode"] == "damage" {
            let mut defender = x["defender"].clone();
            let mut i = 0usize;
            let randoms = x["randoms"].as_array().unwrap();
            let result = combat_formula::damage_with(
                &x["attacker"],
                &mut defender,
                &x["skill"],
                &x["context"],
                &mut || {
                    let v = randoms[i].as_f64().unwrap();
                    i += 1;
                    v
                },
            )
            .unwrap();
            json!({"result":result,"defender":defender,"draws":i})
        } else if x["mode"] == "rebound" {
            combat_formula::rebound(
                &x["attacker"],
                &x["defender"],
                x["damage"].as_f64().unwrap(),
                x["source"].as_f64().unwrap(),
                x["battle"].as_str().unwrap(),
                x["ignore"].as_bool().unwrap(),
                x["random"].as_f64().unwrap(),
            )
            .unwrap()
        } else {
            let a = Point {
                x: x["a"]["x"].as_f64().unwrap(),
                y: x["a"]["y"].as_f64().unwrap(),
            };
            let b = Point {
                x: x["b"]["x"].as_f64().unwrap(),
                y: x["b"]["y"].as_f64().unwrap(),
            };
            let r = x["radius"].as_f64().unwrap();
            json!({"circle":combat_formula::in_range(a,b,r),"x":combat_formula::in_range_x(a,b,r),"y":combat_formula::in_range_y(a,b,r),"left":combat_formula::in_range_x_half(a,b,r,true),"right":combat_formula::in_range_x_half(a,b,r,false),"distance":combat_formula::distance(a,b)})
        };
        println!("{}", v);
    }
}
