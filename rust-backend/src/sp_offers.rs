//! Banner-specific ticket packages and unlocks, using stable Python-compatible IDs.
use crate::{inventory, rewards::Rewards, storage::WriteError};
use rusqlite::Transaction;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

pub fn base_id(id: &str) -> i64 {
    let digest = Sha256::digest(id.as_bytes());
    1_000_000
        + (u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]) as i64 % 9_000_000)
            * 100
}

pub fn refresh(
    p: &mut Value,
    banner: Option<&Value>,
    entities: &crate::inventory_grant::Entities,
) -> Result<(), WriteError> {
    let goods = p["extra"]["goodsList"]
        .as_object_mut()
        .ok_or(WriteError::Rejected)?;
    // Generated SP IDs are at least one million. Keep suspicious low-ID entries
    // fail-closed rather than silently replacing them with ordinary shop goods.
    goods.retain(|k, v| {
        v.get("spBannerId").is_none() || k.parse::<i64>().map_or(true, |id| id < 1_000_000)
    });
    let Some(b) = banner else { return Ok(()) };
    let id = b["id"].as_str().ok_or(WriteError::Rejected)?;
    let offers = b["offers"].as_array().cloned().unwrap_or_default();
    let s = &p["privateActivities"]["spCampaigns"][id];
    let day = s["gemDay"].as_str().ok_or(WriteError::Rejected)?;
    let mut generated = Map::new();
    let base = base_id(id);
    for i in 0..offers.len() + 2 {
        let unlock = if i == offers.len() {
            Some("login")
        } else if i == offers.len() + 1 {
            Some("pass")
        } else {
            None
        };
        let row = if let Some(kind) = unlock {
            json!({"costGem":b[format!("{kind}UnlockGem")],"currency":b.get(format!("{kind}UnlockCurrency")).and_then(Value::as_str).unwrap_or("gem"),"limit":1,"rewards":[]})
        } else {
            offers[i].clone()
        };
        let price = row["costGem"]
            .as_i64()
            .filter(|v| *v >= 0)
            .ok_or(WriteError::Rejected)?;
        let limit = row["limit"]
            .as_i64()
            .filter(|v| *v > 0)
            .ok_or(WriteError::Rejected)?;
        let voucher = match row["currency"].as_str().unwrap_or("gem") {
            "gem" => false,
            "voucher" => true,
            _ => return Err(WriteError::Rejected),
        };
        let used = if let Some(kind) = unlock {
            i64::from(s[format!("{kind}Unlocked")] == true)
        } else {
            s["offers"][format!("{day}:{i}")].as_i64().unwrap_or(0)
        };
        let role = if unlock.is_none() {
            row["rewards"]
                .as_array()
                .ok_or(WriteError::Rejected)?
                .iter()
                .any(|r| {
                    r["entityId"]
                        .as_i64()
                        .and_then(|id| entities.get(id).ok())
                        .is_some_and(|r| r["type"] == "role")
                })
        } else {
            false
        };
        let label = if let Some(kind) = unlock {
            format!("Mở khóa {kind}")
        } else {
            format!(
                "{} · {} {}",
                b["name"].as_str().unwrap_or("Sự kiện SP"),
                if role { "Mua tướng" } else { "Gói vé" },
                i + 1
            )
        };
        let ident = base.checked_add(i as i64).ok_or(WriteError::Rejected)?;
        generated.insert(ident.to_string(),json!({"id":ident,"name":label,"price":price,"privateCostGem":if voucher{0}else{price},"show":format!("{price} {}",if voucher{"vé"}else{"Gem"}),"gem":0,"gift":0,"dailyGem":0,"priceRate":1,"isNoUsePoint":!voucher,"spBannerId":id,"spOfferIndex":i,"privateLimit":limit,"privateUsed":used,"needPoint":if voucher{price}else{0},"point":false,"desc":if voucher{"Đổi bằng vé nạp"}else{"Đổi bằng Gem trong game."}}));
    }
    p["extra"]["goodsList"]
        .as_object_mut()
        .ok_or(WriteError::Rejected)?
        .extend(generated);
    Ok(())
}

pub fn purchase(
    tx: &Transaction<'_>,
    p: &mut Value,
    rewards: &Rewards,
    action: &str,
    args: &Map<String, Value>,
    now: i64,
) -> Result<Value, WriteError> {
    let (_, banner) = crate::sp_banner::current(tx, now)?;
    let b = banner.ok_or(WriteError::Rejected)?;
    let id = b["id"].as_str().ok_or(WriteError::Rejected)?;
    let goods_id = match action {
        "buyGemGoods" => args.get("id"),
        "costTopUpPoint" => args.get("goodsId"),
        _ => None,
    }
    .and_then(Value::as_i64)
    .ok_or(WriteError::Rejected)?;
    let i = goods_id
        .checked_sub(base_id(id))
        .and_then(|v| usize::try_from(v).ok())
        .ok_or(WriteError::Rejected)?;
    let offers = b["offers"].as_array().cloned().unwrap_or_default();
    let n = offers.len();
    if i >= n + 2 {
        return Err(WriteError::Rejected);
    }
    let shown = &p["extra"]["goodsList"][goods_id.to_string()];
    if shown["spBannerId"] != id || shown["spOfferIndex"].as_u64() != Some(i as u64) {
        return Err(WriteError::Rejected);
    }
    let price = shown["price"]
        .as_i64()
        .filter(|v| *v >= 0)
        .ok_or(WriteError::Rejected)?;
    let limit = shown["privateLimit"].as_i64().ok_or(WriteError::Rejected)?;
    let used = shown["privateUsed"].as_i64().ok_or(WriteError::Rejected)?;
    if used >= limit {
        return Err(WriteError::Rejected);
    }
    let voucher = if i < n {
        offers[i]["currency"].as_str().unwrap_or("gem") == "voucher"
    } else {
        b[format!("{}UnlockCurrency", if i == n { "login" } else { "pass" })]
            .as_str()
            .unwrap_or("gem")
            == "voucher"
    };
    if voucher {
        if action != "costTopUpPoint" {
            return Err(WriteError::Rejected);
        }
        inventory::consume(p, 2, price, now).map_err(|_| WriteError::Rejected)?;
        let credit = p["privateActivities"]["spCampaigns"][id]["credit"]
            .as_i64()
            .ok_or(WriteError::Rejected)?;
        p["privateActivities"]["spCampaigns"][id]["credit"] =
            json!(credit.checked_add(price).ok_or(WriteError::Rejected)?);
    } else {
        if action != "buyGemGoods" || args.get("costGem").and_then(Value::as_i64) != Some(price) {
            return Err(WriteError::Rejected);
        }
        inventory::consume(p, 102, price, now).map_err(|_| WriteError::Rejected)?;
    }
    if i >= n {
        p["privateActivities"]["spCampaigns"][id]
            [format!("{}Unlocked", if i == n { "login" } else { "pass" })] = json!(true);
        return Ok(json!({}));
    }
    let day = p["privateActivities"]["spCampaigns"][id]["gemDay"]
        .as_str()
        .ok_or(WriteError::Rejected)?
        .to_owned();
    p["privateActivities"]["spCampaigns"][id]["offers"][format!("{day}:{i}")] =
        json!(used.checked_add(1).ok_or(WriteError::Rejected)?);
    rewards
        .grant(
            p,
            offers[i]["rewards"]
                .as_array()
                .ok_or(WriteError::Rejected)?,
            now,
        )
        .map_err(|_| WriteError::Rejected)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn id_matches_python_sha256() {
        assert_eq!(base_id("test-sp"), 198_618_500);
    }
}
