//! Read-only access to the existing Python server's SQLite player records.
//! This module is for compatibility verification; it cannot modify live data.
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::{Map, Value};
use std::path::Path;

#[derive(Debug)]
pub enum ReadError { Database(rusqlite::Error), Json(serde_json::Error), NotObject }
impl From<rusqlite::Error> for ReadError { fn from(e: rusqlite::Error) -> Self { Self::Database(e) } }
impl From<serde_json::Error> for ReadError { fn from(e: serde_json::Error) -> Self { Self::Json(e) } }

pub struct ProfileReader { conn: Connection }
impl ProfileReader {
    /// Open an existing database without creating it or taking write access.
    pub fn open(path: &Path) -> Result<Self, ReadError> {
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        Ok(Self { conn })
    }
    pub fn player(&self, account: i64) -> Result<Option<Map<String, Value>>, ReadError> {
        let row: Option<String> = self.conn.query_row(
            "SELECT data FROM players WHERE account = ?1", [account], |r| r.get(0)
        ).optional()?;
        row.map(|data| match serde_json::from_str::<Value>(&data)? {
            Value::Object(p) => Ok(p), _ => Err(ReadError::NotObject),
        }).transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};
    #[test]
    fn reads_existing_unicode_profile_without_creating_or_writing() {
        let unique=SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let path=std::env::temp_dir().join(format!("db2-rust-storage-{unique}.sqlite"));
        {
            let db=Connection::open(&path).unwrap();
            db.execute_batch("CREATE TABLE players(id INTEGER PRIMARY KEY, account INTEGER UNIQUE, data TEXT NOT NULL)").unwrap();
            db.execute("INSERT INTO players VALUES(1,7,?1)",[r#"{"name":"Rồng Thần","coin":99999999999999999999,"bag":{"items":{"1":{"count":3}}}}"#]).unwrap();
        }
        let reader=ProfileReader::open(&path).unwrap();
        let p=reader.player(7).unwrap().unwrap();assert_eq!(p["name"],"Rồng Thần");
        assert_eq!(p["coin"].to_string(),"99999999999999999999");assert_eq!(p["bag"]["items"]["1"]["count"],3);
        assert!(reader.player(8).unwrap().is_none());drop(reader);std::fs::remove_file(&path).unwrap();
        assert!(ProfileReader::open(&path).is_err());assert!(!path.exists());
    }
}
