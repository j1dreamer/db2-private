//! Atomic fragment, hero and stone composition from shipped game tables.
use crate::{catalog, inventory, rewards::Rewards};
use num_bigint::BigInt;
use num_traits::ToPrimitive;
use serde_json::{json, Map, Value};
use std::{collections::HashMap, path::Path, str::FromStr};
#[derive(Debug)]
pub enum CraftError {
    Invalid,
    Insufficient,
    Owned,
    Data,
}
pub struct Crafting {
    fragments: HashMap<(String, i64), Value>,
    souls: HashMap<i64, Value>,
}
impl Crafting {
    pub fn load(root: &Path) -> Result<Self, CraftError> {
        let mut fragments = HashMap::new();
        for typ in ["artifact", "fruit", "ship"] {
            for row in catalog::table(root, typ).map_err(|_| CraftError::Data)? {
                let f = row["fragmentId"].as_i64().ok_or(CraftError::Data)?;
                fragments.entry((typ.to_string(), f)).or_insert(row);
            }
        }
        let mut souls = HashMap::new();
        for row in catalog::table(root, "soul").map_err(|_| CraftError::Data)? {
            let class = row["classId"].as_i64().ok_or(CraftError::Data)?;
            souls.entry(class).or_insert(row);
        }
        Ok(Self { fragments, souls })
    }
    pub fn compose(
        &self,
        rewards: &Rewards,
        player: &mut Value,
        action: &str,
        args: &Map<String, Value>,
        now: i64,
    ) -> Result<Value, CraftError> {
        let mut p = player.clone();
        let (id, count, extra) = match action {
            "composeRole" => {
                let class = arg(args, "classId")?;
                let soul = self.souls.get(&class).ok_or(CraftError::Invalid)?;
                for role in p
                    .pointer("/team/roles")
                    .and_then(Value::as_object)
                    .ok_or(CraftError::Data)?
                    .values()
                {
                    let id = role["kindId"].as_i64().ok_or(CraftError::Data)?;
                    if rewards.entities.get(id).map_err(|_| CraftError::Data)?["classId"].as_i64()
                        == Some(class)
                    {
                        return Err(CraftError::Owned);
                    }
                }
                let star = soul["star"]
                    .as_i64()
                    .filter(|s| (1..=3).contains(s))
                    .ok_or(CraftError::Invalid)?;
                let frag = soul["kindId"].as_i64().ok_or(CraftError::Data)?;
                consume(&mut p, frag, [0, 10, 30, 60][star as usize], now)?;
                consume(&mut p, 101, [0, 1000, 35000, 120000][star as usize], now)?;
                (
                    soul["roleId"].as_i64().ok_or(CraftError::Data)?,
                    1,
                    json!({"star":star}),
                )
            }
            "composeArtifact" | "composeFruit" | "composeShip" => {
                let typ = match action {
                    "composeArtifact" => "artifact",
                    "composeFruit" => "fruit",
                    _ => "ship",
                };
                let frag = arg(args, "fragmentId")?;
                let row = self
                    .fragments
                    .get(&(typ.to_string(), frag))
                    .ok_or(CraftError::Invalid)?;
                let id = row["kindId"].as_i64().ok_or(CraftError::Data)?;
                if typ == "ship"
                    && p.pointer("/bag/items")
                        .and_then(Value::as_object)
                        .ok_or(CraftError::Data)?
                        .values()
                        .any(|v| v["kindId"].as_i64() == Some(id))
                {
                    return Err(CraftError::Owned);
                }
                let config = rewards
                    .entities
                    .constants()
                    .pointer(&format!("/server/{}/CONSTS", typ.to_uppercase()))
                    .ok_or(CraftError::Data)?;
                consume(
                    &mut p,
                    frag,
                    config["COMPOSE_REQUIRED_FRAGMENT_COUNT"]
                        .as_i64()
                        .ok_or(CraftError::Data)?,
                    now,
                )?;
                consume(
                    &mut p,
                    101,
                    config["COMPOSE_COST_COIN"]
                        .as_i64()
                        .ok_or(CraftError::Data)?,
                    now,
                )?;
                (id, 1, json!({}))
            }
            "composeItem" => {
                let id = arg(args, "kindId")?;
                let row = rewards.entities.get(id).map_err(|_| CraftError::Invalid)?;
                if row["type"] != "stone" {
                    return Err(CraftError::Invalid);
                }
                let ids = row["requiredIds"]
                    .as_array()
                    .filter(|a| !a.is_empty())
                    .ok_or(CraftError::Invalid)?;
                let counts = row["requiredCounts"].as_array().ok_or(CraftError::Data)?;
                let all = match args.get("isAll") {
                    None => false,
                    Some(Value::Bool(b)) => *b,
                    _ => return Err(CraftError::Invalid),
                };
                let mut amount = 1000i64;
                for (id, n) in ids.iter().zip(counts) {
                    let id = id.as_i64().ok_or(CraftError::Data)?;
                    let n = n.as_i64().filter(|v| *v > 0).ok_or(CraftError::Data)?;
                    let available = inventory::stack_count(&p, id, now)
                        .map_err(|_| CraftError::Data)?
                        / BigInt::from(n);
                    amount = amount.min(available.to_i64().unwrap_or(i64::MAX));
                }
                let cost = row["requiredCoin"].as_i64().unwrap_or(0);
                if cost > 0 {
                    let coin = BigInt::from_str(
                        &p["coin"].as_number().ok_or(CraftError::Data)?.to_string(),
                    )
                    .map_err(|_| CraftError::Data)?
                        / BigInt::from(cost);
                    amount = amount.min(coin.to_i64().unwrap_or(i64::MAX));
                }
                if !all {
                    amount = amount.min(1)
                }
                if amount <= 0 {
                    return Err(CraftError::Insufficient);
                }
                for (id, n) in ids.iter().zip(counts) {
                    consume(
                        &mut p,
                        id.as_i64().ok_or(CraftError::Data)?,
                        n.as_i64()
                            .ok_or(CraftError::Data)?
                            .checked_mul(amount)
                            .ok_or(CraftError::Data)?,
                        now,
                    )?;
                }
                consume(
                    &mut p,
                    101,
                    cost.checked_mul(amount).ok_or(CraftError::Data)?,
                    now,
                )?;
                (id, amount, json!({}))
            }
            _ => return Err(CraftError::Invalid),
        };
        let out = rewards
            .grant(
                &mut p,
                &[json!({"entityId":id,"count":count,"extra":extra})],
                now,
            )
            .map_err(|_| CraftError::Data)?;
        *player = p;
        Ok(out)
    }
}
fn arg(args: &Map<String, Value>, k: &str) -> Result<i64, CraftError> {
    args.get(k)
        .and_then(Value::as_i64)
        .filter(|v| (1..=1_000_000_000).contains(v))
        .ok_or(CraftError::Invalid)
}
fn consume(p: &mut Value, id: i64, count: i64, now: i64) -> Result<(), CraftError> {
    inventory::consume(p, id, count, now).map_err(|_| CraftError::Insufficient)
}
