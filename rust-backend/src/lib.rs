//! Pomelo frame and message encoding compatible with the current game client.
//! This is a migration component, not yet a standalone game server.
pub mod artifact_upgrade;
pub mod auth;
pub mod awakening;
pub mod boxes;
pub mod capsule;
pub mod catalog;
pub mod chat;
pub mod combat_actions;
pub mod combat_ai;
pub mod combat_ai_manager;
pub mod combat_behavior;
pub mod combat_character;
pub mod combat_dynamic;
pub mod combat_formula;
pub mod combat_input;
pub mod combat_move;
pub mod combat_rng;
pub mod combat_skill;
pub mod combat_static;
pub mod combat_static_energy;
pub mod combat_status;
pub mod combat_target;
pub mod combat_timer;
pub mod crafting;
pub mod drops;
pub mod endless;
pub mod friendship;
pub mod gear;
pub mod inventory;
pub mod inventory_grant;
pub mod item_use;
pub mod map_actions;
pub mod map_rewards;
pub mod network;
pub mod player_ops;
pub mod progression;
pub mod rank;
pub mod rewards;
pub mod role_evolution;
pub mod role_recalc;
pub mod role_star;
pub mod sell;
pub mod ship_upgrade;
pub mod shop_buy;
pub mod shop_refresh;
pub mod soul;
pub mod stage_rules;
pub mod star_sign;
pub mod state;
pub mod storage;
pub mod task_claim;
pub mod tasks;
pub mod team_equipment;
pub mod training;
use serde_json::{Map, Value};

const MAX_BODY: usize = 0x00ff_ffff;

#[derive(Debug, PartialEq, Eq)]
pub enum ProtocolError {
    PacketTooLarge,
    TruncatedHeader,
    TruncatedPacket,
    EmptyMessage,
    UnexpectedMessageKind,
    TruncatedId,
    InvalidId,
    CompressedRoute,
    MissingRoute,
    TruncatedRoute,
    InvalidUtf8,
    InvalidJson,
    ExpectedObject,
    InvalidPushRoute,
}

pub fn package(kind: u8, body: &[u8]) -> Result<Vec<u8>, ProtocolError> {
    if body.len() > MAX_BODY {
        return Err(ProtocolError::PacketTooLarge);
    }
    let size = body.len();
    let mut out = Vec::with_capacity(size + 4);
    out.extend_from_slice(&[kind, (size >> 16) as u8, (size >> 8) as u8, size as u8]);
    out.extend_from_slice(body);
    Ok(out)
}

pub fn packages(mut bytes: &[u8]) -> Result<Vec<(u8, &[u8])>, ProtocolError> {
    let mut out = Vec::new();
    while !bytes.is_empty() {
        if bytes.len() < 4 {
            return Err(ProtocolError::TruncatedHeader);
        }
        let size = ((bytes[1] as usize) << 16) | ((bytes[2] as usize) << 8) | bytes[3] as usize;
        if bytes.len() - 4 < size {
            return Err(ProtocolError::TruncatedPacket);
        }
        out.push((bytes[0], &bytes[4..4 + size]));
        bytes = &bytes[4 + size..];
    }
    Ok(out)
}

#[derive(Debug, PartialEq)]
pub struct Request {
    pub id: u64,
    pub route: String,
    pub body: Map<String, Value>,
}

pub fn request(bytes: &[u8]) -> Result<Request, ProtocolError> {
    let flag = *bytes.first().ok_or(ProtocolError::EmptyMessage)?;
    let kind = (flag >> 1) & 7;
    if kind > 1 {
        return Err(ProtocolError::UnexpectedMessageKind);
    }
    let mut pos = 1;
    let mut id = 0u64;
    if kind == 0 {
        let mut done = false;
        for shift in (0..35).step_by(7) {
            let byte = *bytes.get(pos).ok_or(ProtocolError::TruncatedId)?;
            pos += 1;
            id |= ((byte & 127) as u64) << shift;
            if byte < 128 {
                done = true;
                break;
            }
        }
        if !done {
            return Err(ProtocolError::InvalidId);
        }
    }
    if flag & 1 != 0 {
        return Err(ProtocolError::CompressedRoute);
    }
    let len = *bytes.get(pos).ok_or(ProtocolError::MissingRoute)? as usize;
    pos += 1;
    let route_bytes = bytes
        .get(pos..pos + len)
        .ok_or(ProtocolError::TruncatedRoute)?;
    pos += len;
    let route = std::str::from_utf8(route_bytes)
        .map_err(|_| ProtocolError::InvalidUtf8)?
        .to_owned();
    let json: Value =
        serde_json::from_slice(&bytes[pos..]).map_err(|_| ProtocolError::InvalidJson)?;
    let body = match json {
        Value::Object(v) => v,
        _ => return Err(ProtocolError::ExpectedObject),
    };
    Ok(Request { id, route, body })
}

pub fn response(mut id: u64, body: &Value) -> Result<Vec<u8>, ProtocolError> {
    let mut message = vec![4];
    loop {
        let part = (id & 127) as u8;
        id >>= 7;
        message.push(part | if id > 0 { 128 } else { 0 });
        if id == 0 {
            break;
        }
    }
    message.extend(serde_json::to_vec(body).map_err(|_| ProtocolError::InvalidJson)?);
    package(4, &message)
}

pub fn push(route: &str, body: &Value) -> Result<Vec<u8>, ProtocolError> {
    if route.is_empty() || route.len() > 255 {
        return Err(ProtocolError::InvalidPushRoute);
    }
    let mut message = vec![6, route.len() as u8];
    message.extend_from_slice(route.as_bytes());
    message.extend(serde_json::to_vec(body).map_err(|_| ProtocolError::InvalidJson)?);
    package(4, &message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn packets_round_trip_and_truncation() {
        let mut p = package(1, b"{}").unwrap();
        p.extend(package(4, b"abc").unwrap());
        assert_eq!(
            packages(&p).unwrap(),
            vec![(1, b"{}".as_slice()), (4, b"abc".as_slice())]
        );
        assert_eq!(packages(&[1, 0, 0]), Err(ProtocolError::TruncatedHeader));
        assert_eq!(
            packages(&[1, 0, 0, 2, 0]),
            Err(ProtocolError::TruncatedPacket)
        );
    }
    #[test]
    fn request_varints_and_object() {
        let route = b"logic.teamHandler.soulRole";
        let mut p = vec![0, 0xac, 0x02, route.len() as u8];
        p.extend(route);
        p.extend(b"{\"teamIndex\":1}");
        let r = request(&p).unwrap();
        assert_eq!(r.id, 300);
        assert_eq!(r.route, "logic.teamHandler.soulRole");
        assert_eq!(r.body["teamIndex"], 1);
        let mut bad = p.clone();
        *bad.last_mut().unwrap() = b']';
        assert_eq!(request(&bad), Err(ProtocolError::InvalidJson));
    }
    #[test]
    fn response_and_push_match_wire_bytes() {
        assert_eq!(
            response(300, &json!({"code":200})).unwrap(),
            b"\x04\x00\x00\x0f\x04\xac\x02{\"code\":200}"
        );
        assert_eq!(
            push("x", &json!({})).unwrap(),
            b"\x04\x00\x00\x05\x06\x01x{}"
        );
    }
    #[test]
    fn reject_compressed_and_invalid_ids() {
        assert_eq!(
            request(&[1, 0, 0, b'{', b'}']),
            Err(ProtocolError::CompressedRoute)
        );
        assert_eq!(
            request(&[0, 128, 128, 128, 128, 128]),
            Err(ProtocolError::InvalidId)
        );
        assert_eq!(push("", &json!({})), Err(ProtocolError::InvalidPushRoute));
    }
}

pub mod combat_special;

pub mod combat_dynamic_schedule;

pub mod combat_dynamic_energy;

pub mod combat_periodic_energy;

pub mod combat_damage;

pub mod combat_special_health;

pub mod combat_dynamic_skill;

pub mod combat_activate;

pub mod combat_truth;

pub mod combat_health_trigger;

pub mod combat_remove_effect;

pub mod combat_helper;

pub mod combat_status_activation;

pub mod combat_static_lifecycle;

pub mod combat_buff_battle;

pub mod combat_buff_runtime;

pub mod combat_periodic_energy_runtime;

pub mod combat_scheduler;

pub mod mail_send;

pub mod daily_vouchers;

pub mod gift_code;

pub mod rename;

pub mod activity_repeat;

pub mod activity_daily;

pub mod activity_config;

pub mod activity_task_claim;

pub mod activity_login;

pub mod activity_vip;

pub mod activity_dream_card;

pub mod activity_save_select;

pub mod exchange4;
pub mod exchange_core;

pub mod exchange_catalog;

pub mod goods_core;

pub mod goods_catalog;

pub mod offer_core;

pub mod offer_catalog;

pub mod custom_event_rules;

pub mod custom_events;

pub mod activity_icons;

pub mod star_score;

pub mod recruit_reference;

pub mod recruit_progress;

pub mod recruit_settlement;

pub mod recruit_backfill;

pub mod dream_step;

pub mod dream_rotation;

pub mod dream_board;

pub mod activity_wheel;

pub mod sp_wish_core;

pub mod sp_banner;

pub mod sp_offers;

pub mod sp_panels;

pub mod sp_settlement;

pub mod sp_exchange;
