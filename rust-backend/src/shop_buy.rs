//! Atomic purchases from the standard shop stock already stored on a profile.
use crate::{inventory, rewards::Rewards, storage::WriteError};
use serde_json::{json, Map, Value};

fn integer_arg(value: Option<&Value>) -> Result<i64, WriteError> {
    match value {
        Some(Value::Number(n)) => n.as_i64().filter(|v| *v > 0).ok_or(WriteError::Rejected),
        Some(Value::String(s)) if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) => s
            .parse::<i64>()
            .ok()
            .filter(|v| *v > 0)
            .ok_or(WriteError::Rejected),
        _ => Err(WriteError::Rejected),
    }
}

fn unlocked(rewards: &Rewards, player: &Value, kind: i64) -> bool {
    let levels = &rewards.entities.constants()["client"]["CONSTS"]["UNLOCK_LEVEL"];
    let key = match kind {
        9 => "WORSHIP_BATTLE",
        12 => "ISLAND",
        13 => "TOP_ARENA_3V3",
        14 => "STAR_SIGN",
        _ => "SHOP",
    };
    let required = levels[key].as_i64().unwrap_or(1);
    player["level"].as_i64().unwrap_or(0) >= required
}

pub fn buy(
    tx: &rusqlite::Transaction<'_>,
    rewards: &Rewards,
    player: &mut Value,
    args: &Map<String, Value>,
    now: i64,
) -> Result<Value, WriteError> {
    let id = integer_arg(args.get("kindId"))?;
    let goods = player["shop"]["goodsMap"]
        .as_object()
        .ok_or(WriteError::InvalidProfile)?;
    let matches: Vec<(i64, Value)> = goods
        .iter()
        .filter_map(|(shop, entries)| {
            let kind = shop.parse::<i64>().ok()?;
            let row = entries.get(id.to_string())?.as_object()?;
            Some((kind, Value::Object(row.clone())))
        })
        .collect();
    if matches.len() != 1 {
        return Err(WriteError::Rejected);
    }
    let (shop_kind, item) = &matches[0];
    if !(1..=14).contains(shop_kind) || !unlocked(rewards, player, *shop_kind) {
        return Err(WriteError::Rejected);
    }
    if item["isSaleOut"].as_bool().unwrap_or(false)
        || player["vip"]["level"].as_i64().unwrap_or(0)
            < item["requireVip"].as_i64().unwrap_or(i64::MAX)
        || item["moneyId"].as_i64() == Some(1)
    {
        return Err(WriteError::Rejected);
    }
    let price = item["price"]
        .as_i64()
        .filter(|n| *n >= 0)
        .ok_or(WriteError::InvalidProfile)?;
    let currency = item["moneyId"].as_i64().ok_or(WriteError::InvalidProfile)?;
    let entity = item["entityId"]
        .as_i64()
        .ok_or(WriteError::InvalidProfile)?;
    let count = item["count"]
        .as_i64()
        .filter(|n| (1..=1_000_000_000).contains(n))
        .ok_or(WriteError::InvalidProfile)?;
    inventory::consume(player, currency, price, now).map_err(|_| WriteError::Rejected)?;
    let entity_count_map = rewards
        .grant(
            player,
            &[json!({"entityId":entity,"count":count,"extra":{}})],
            now,
        )
        .map_err(|_| WriteError::Rejected)?;
    if !item["isUnlimit"].as_bool().unwrap_or(false) {
        player["shop"]["goodsMap"][shop_kind.to_string()][id.to_string()]["isSaleOut"] =
            json!(true);
    }
    tx.execute(
        "INSERT INTO audit(created,action,detail) VALUES(?1,'buy_shop',?2)",
        rusqlite::params![
            now / 1000,
            json!({"player":player["id"],"shop":shop_kind,"id":id,"count":count}).to_string()
        ],
    )?;
    Ok(entity_count_map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    #[test]
    fn purchase_deducts_once_grants_and_marks_limited_stock_sold() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tables");
        let rewards = Rewards::load(&root).unwrap();
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE audit(id INTEGER PRIMARY KEY,created INTEGER,action TEXT,detail TEXT);",
        )
        .unwrap();
        let tx = db.transaction().unwrap();
        let mut player = json!({"id":7,"level":100,"coin":1000,"gem":0,"costGem":0,"vip":{"level":0},
            "bag":{"lastIdx":1,"items":{}},"shop":{"goodsMap":{"1":{"9001":{"entityId":101,"moneyId":101,"count":1,"price":100,"isSaleOut":false,"requireVip":0,"isUnlimit":false}}}}});
        let args = serde_json::from_value(json!({"kindId":9001})).unwrap();
        let granted = buy(&tx, &rewards, &mut player, &args, 10_000).unwrap();
        assert_eq!(player["coin"], 901);
        assert_eq!(player["shop"]["goodsMap"]["1"]["9001"]["isSaleOut"], true);
        assert_eq!(granted["101"], 1);
        assert!(buy(&tx, &rewards, &mut player, &args, 10_000).is_err());
        tx.rollback().unwrap();
    }
}
