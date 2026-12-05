//! Player rename rules with transactional case-insensitive uniqueness.
use crate::{inventory, storage::WriteError};
use rusqlite::{params, Transaction};
use serde_json::{json, Value};
use unicode_casefold::UnicodeCaseFold;
use unicode_general_category::{get_general_category, GeneralCategory};

pub fn rename(
    tx: &Transaction<'_>,
    player: &mut Value,
    input: &Value,
    now: i64,
) -> Result<(), WriteError> {
    let raw = input.as_str().ok_or(WriteError::Rejected)?;
    if raw.trim().is_empty()
        || raw.contains(['<', '>'])
        || raw.chars().any(|c| {
            c != ' '
                && matches!(
                    get_general_category(c),
                    GeneralCategory::Control
                        | GeneralCategory::Format
                        | GeneralCategory::Surrogate
                        | GeneralCategory::PrivateUse
                        | GeneralCategory::Unassigned
                        | GeneralCategory::LineSeparator
                        | GeneralCategory::ParagraphSeparator
                        | GeneralCategory::SpaceSeparator
                )
        })
    {
        return Err(WriteError::Rejected);
    }
    let name = raw.trim();
    if name.encode_utf16().count() > 10 {
        return Err(WriteError::Rejected);
    }
    let id = player["id"].as_i64().ok_or(WriteError::Rejected)?;
    let username = player["userName"].as_str().ok_or(WriteError::Rejected)?;
    let prior = player["name"].as_str().ok_or(WriteError::Rejected)?;
    if name == username {
        return Err(WriteError::Rejected);
    }
    if name == prior {
        return Ok(());
    }
    let folded: String = name.case_fold().collect();
    let mut stmt = tx.prepare("SELECT data FROM players WHERE id<>?1")?;
    let rows = stmt.query_map([id], |r| r.get::<_, String>(0))?;
    for row in rows {
        let other: Value = serde_json::from_str(&row?)?;
        if other["name"]
            .as_str()
            .unwrap_or("")
            .case_fold()
            .eq(folded.chars())
        {
            return Err(WriteError::Rejected);
        }
    }
    let count = match player.get("privateRenameCount") {
        Some(v) => v.as_i64().ok_or(WriteError::Rejected)?,
        None => {
            if prior == username {
                0
            } else {
                1
            }
        }
    };
    let cost = if count == 0 { 0 } else { 100 };
    inventory::consume(player, 102, cost, now).map_err(|_| WriteError::Rejected)?;
    player["name"] = json!(name);
    player["privateRenameCount"] = json!(count.checked_add(1).ok_or(WriteError::Rejected)?);
    tx.execute(
        "INSERT INTO audit(created,action,detail) VALUES(?1,'rename',?2)",
        params![now / 1000, json!({"player":id,"cost":cost}).to_string()],
    )?;
    Ok(())
}
