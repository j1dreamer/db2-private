//! Read-only access to the existing Python server's SQLite player records.
//! This module is for compatibility verification; it cannot modify live data.
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::{Map, Value};
use std::path::Path;

#[derive(Debug)]
pub enum ReadError {
    Database(rusqlite::Error),
    Json(serde_json::Error),
    NotObject,
}
impl From<rusqlite::Error> for ReadError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Database(e)
    }
}
impl From<serde_json::Error> for ReadError {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}

pub struct ProfileReader {
    conn: Connection,
}
impl ProfileReader {
    /// Open an existing database without creating it or taking write access.
    pub fn open(path: &Path) -> Result<Self, ReadError> {
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        Ok(Self { conn })
    }
    pub fn player(&self, account: i64) -> Result<Option<Map<String, Value>>, ReadError> {
        let row: Option<String> = self
            .conn
            .query_row(
                "SELECT data FROM players WHERE account = ?1",
                [account],
                |r| r.get(0),
            )
            .optional()?;
        row.map(|data| match serde_json::from_str::<Value>(&data)? {
            Value::Object(p) => Ok(p),
            _ => Err(ReadError::NotObject),
        })
        .transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};
    #[test]
    fn reads_existing_unicode_profile_without_creating_or_writing() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("db2-rust-storage-{unique}.sqlite"));
        {
            let db = Connection::open(&path).unwrap();
            db.execute_batch("CREATE TABLE players(id INTEGER PRIMARY KEY, account INTEGER UNIQUE, data TEXT NOT NULL)").unwrap();
            db.execute("INSERT INTO players VALUES(1,7,?1)",[r#"{"name":"Rồng Thần","coin":99999999999999999999,"bag":{"items":{"1":{"count":3}}}}"#]).unwrap();
        }
        let reader = ProfileReader::open(&path).unwrap();
        let p = reader.player(7).unwrap().unwrap();
        assert_eq!(p["name"], "Rồng Thần");
        assert_eq!(p["coin"].to_string(), "99999999999999999999");
        assert_eq!(p["bag"]["items"]["1"]["count"], 3);
        assert!(reader.player(8).unwrap().is_none());
        drop(reader);
        std::fs::remove_file(&path).unwrap();
        assert!(ProfileReader::open(&path).is_err());
        assert!(!path.exists());
    }
}

use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive, Zero};
use rusqlite::{Transaction, TransactionBehavior};
use std::str::FromStr;

#[derive(Debug)]
pub enum WriteError {
    Database(rusqlite::Error),
    Json(serde_json::Error),
    MissingPlayer,
    InvalidProfile,
    NumericOverflow,
    Rejected,
}
impl From<rusqlite::Error> for WriteError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Database(e)
    }
}
impl From<serde_json::Error> for WriteError {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}
fn cost_gem(profile: &Value) -> Result<BigInt, WriteError> {
    match profile.get("costGem") {
        None => Ok(BigInt::zero()),
        Some(Value::Number(n)) => {
            BigInt::from_str(&n.to_string()).map_err(|_| WriteError::InvalidProfile)
        }
        _ => Err(WriteError::InvalidProfile),
    }
}
/// A transactional writer for an existing compatible database. Calling code
/// must implement all relevant refresh, reward, audit and notification rules.
pub struct ProfileStore {
    conn: Connection,
}
impl ProfileStore {
    pub fn open(path: &Path) -> Result<Self, WriteError> {
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        Ok(Self { conn })
    }
    /// Run game changes, SQL counters and the player write atomically. A
    /// callback error or SQLite failure rolls back all changes.
    pub fn mutate<T, F>(
        &mut self,
        account: i64,
        now_seconds: i64,
        operation: F,
    ) -> Result<T, WriteError>
    where
        F: FnOnce(&Transaction<'_>, &mut Value) -> Result<T, WriteError>,
    {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let row: Option<(i64, String)> = tx
            .query_row(
                "SELECT id,data FROM players WHERE account=?1",
                [account],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let (id, data) = row.ok_or(WriteError::MissingPlayer)?;
        let mut profile: Value = serde_json::from_str(&data)?;
        if profile.get("id").and_then(Value::as_i64) != Some(id) {
            return Err(WriteError::InvalidProfile);
        }
        let prior = cost_gem(&profile)?;
        let result = operation(&tx, &mut profile)?;
        if profile.get("id").and_then(Value::as_i64) != Some(id) {
            return Err(WriteError::InvalidProfile);
        }
        let spent = cost_gem(&profile)? - prior;
        if spent.is_positive() {
            let amount = spent.to_i64().ok_or(WriteError::NumericOverflow)?;
            tx.execute("INSERT INTO event_metrics(player,metric,amount,created) VALUES(?1,'gem_spent',?2,?3)",rusqlite::params![id,amount,now_seconds])?;
        }
        let changed = tx.execute(
            "UPDATE players SET data=?1 WHERE id=?2 AND account=?3",
            rusqlite::params![serde_json::to_string(&profile)?, id, account],
        )?;
        if changed != 1 {
            return Err(WriteError::MissingPlayer);
        }
        tx.commit()?;
        Ok(result)
    }
}

#[cfg(test)]
mod write_tests {
    use super::*;
    use serde_json::json;
    use std::time::{SystemTime, UNIX_EPOCH};
    #[test]
    fn transaction_commits_metrics_and_rolls_back_all_failures() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("db2-rust-write-{unique}.sqlite"));
        {
            let db = Connection::open(&path).unwrap();
            db.execute_batch("CREATE TABLE players(id INTEGER PRIMARY KEY,account INTEGER UNIQUE,data TEXT NOT NULL);CREATE TABLE event_metrics(player INTEGER,metric TEXT,amount INTEGER,created INTEGER);CREATE TABLE marker(value INTEGER)").unwrap();
            db.execute(
                "INSERT INTO players VALUES(1,7,?1)",
                [r#"{"id":1,"gem":100,"costGem":2}"#],
            )
            .unwrap();
        }
        let mut db = ProfileStore::open(&path).unwrap();
        let error = db.mutate(7, 42, |tx, p| -> Result<(), WriteError> {
            p["gem"] = json!(1);
            tx.execute("INSERT INTO marker VALUES(1)", [])?;
            Err(WriteError::Rejected)
        });
        assert!(matches!(error, Err(WriteError::Rejected)));
        assert_eq!(
            db.conn
                .query_row("SELECT count(*) FROM marker", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
        let unchanged: String = db
            .conn
            .query_row("SELECT data FROM players WHERE account=7", [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            serde_json::from_str::<Value>(&unchanged).unwrap()["gem"],
            100
        );
        assert!(matches!(
            db.mutate(7, 42, |_, p| {
                p["id"] = json!(2);
                Ok(())
            }),
            Err(WriteError::InvalidProfile)
        ));
        db.mutate(7, 42, |tx, p| {
            p["gem"] = json!(90);
            p["costGem"] = json!(12);
            tx.execute("INSERT INTO marker VALUES(1)", [])?;
            Ok(())
        })
        .unwrap();
        assert_eq!(
            db.conn
                .query_row(
                    "SELECT amount FROM event_metrics WHERE player=1 AND metric='gem_spent'",
                    [],
                    |r| r.get::<_, i64>(0)
                )
                .unwrap(),
            10
        );
        assert_eq!(
            db.conn
                .query_row("SELECT count(*) FROM marker", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
        drop(db);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn simultaneous_updates_do_not_lose_changes() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("db2-rust-concurrent-{unique}.sqlite"));
        {
            let db = Connection::open(&path).unwrap();
            db.execute_batch("CREATE TABLE players(id INTEGER PRIMARY KEY,account INTEGER UNIQUE,data TEXT NOT NULL);CREATE TABLE event_metrics(player INTEGER,metric TEXT,amount INTEGER,created INTEGER)").unwrap();
            db.execute(
                "INSERT INTO players VALUES(1,7,?1)",
                [r#"{"id":1,"gem":0,"costGem":0}"#],
            )
            .unwrap();
        }
        let mut threads = Vec::new();
        for _ in 0..2 {
            let path = path.clone();
            threads.push(std::thread::spawn(move || {
                let mut db = ProfileStore::open(&path).unwrap();
                for _ in 0..20 {
                    db.mutate(7, 1, |_, p| {
                        p["gem"] = json!(p["gem"].as_i64().unwrap() + 1);
                        Ok(())
                    })
                    .unwrap();
                }
            }));
        }
        for thread in threads {
            thread.join().unwrap();
        }
        let db = ProfileReader::open(&path).unwrap();
        assert_eq!(db.player(7).unwrap().unwrap()["gem"], 40);
        drop(db);
        std::fs::remove_file(path).unwrap();
    }
}
