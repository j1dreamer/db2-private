//! Account password and session compatibility with the existing SQLite format.
//! This module does not start a server or migrate an existing database.
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use rand::{rngs::OsRng, RngCore};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use scrypt::{scrypt, Params};
use std::{
    path::Path,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use subtle::ConstantTimeEq;

#[derive(Debug)]
pub enum AuthError {
    Database(rusqlite::Error),
    InvalidCredentials,
    DuplicateName,
    InvalidStoredHash,
    Clock,
}
impl From<rusqlite::Error> for AuthError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Database(e)
    }
}

fn derive_password(password: &str, salt: &[u8]) -> Result<[u8; 64], AuthError> {
    let params = Params::new(14, 8, 1, 64).map_err(|_| AuthError::InvalidStoredHash)?;
    let mut out = [0u8; 64];
    scrypt(password.as_bytes(), salt, &params, &mut out)
        .map_err(|_| AuthError::InvalidStoredHash)?;
    Ok(out)
}
fn now_seconds() -> Result<i64, AuthError> {
    Ok(SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| AuthError::Clock)?
        .as_secs() as i64)
}
/// Uses the original accounts/sessions tables; never creates a new database.
pub struct AccountStore {
    conn: Connection,
}
impl AccountStore {
    pub fn open(path: &Path) -> Result<Self, AuthError> {
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        Ok(Self { conn })
    }
    pub fn register(&self, name: &str, password: &str) -> Result<(), AuthError> {
        if !(3..=40).contains(&name.chars().count())
            || !(6..=256).contains(&password.chars().count())
        {
            return Err(AuthError::InvalidCredentials);
        }
        let mut salt = [0u8; 16];
        OsRng.fill_bytes(&mut salt);
        let password_hash = derive_password(password, &salt)?;
        match self.conn.execute(
            "INSERT INTO accounts(name,salt,password) VALUES(?1,?2,?3)",
            rusqlite::params![name, hex::encode(salt), hex::encode(password_hash)],
        ) {
            Ok(_) => Ok(()),
            Err(rusqlite::Error::SqliteFailure(e, _))
                if e.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE =>
            {
                Err(AuthError::DuplicateName)
            }
            Err(e) => Err(AuthError::Database(e)),
        }
    }
    pub fn login(&self, name: &str, password: &str) -> Result<Option<(i64, String)>, AuthError> {
        let account: Option<(i64, String, String)> = self
            .conn
            .query_row(
                "SELECT id,salt,password FROM accounts WHERE name=?1",
                [name],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let Some((id, salt, expected)) = account else {
            return Ok(None);
        };
        let salt = hex::decode(salt).map_err(|_| AuthError::InvalidStoredHash)?;
        let expected = hex::decode(expected).map_err(|_| AuthError::InvalidStoredHash)?;
        if salt.len() != 16 || expected.len() != 64 {
            return Err(AuthError::InvalidStoredHash);
        }
        let candidate = derive_password(password, &salt)?;
        if !bool::from(candidate.as_slice().ct_eq(&expected)) {
            return Ok(None);
        }
        let mut secret = [0u8; 32];
        OsRng.fill_bytes(&mut secret);
        let token = URL_SAFE_NO_PAD.encode(secret);
        self.conn.execute(
            "INSERT INTO sessions VALUES(?1,?2,?3)",
            rusqlite::params![token, id, now_seconds()? + 86400],
        )?;
        Ok(Some((id, token)))
    }
    pub fn account(&self, token: &str) -> Result<Option<i64>, AuthError> {
        Ok(self
            .conn
            .query_row(
                "SELECT account FROM sessions WHERE token=?1 AND expires>?2",
                rusqlite::params![token, now_seconds()?],
                |r| r.get(0),
            )
            .optional()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};
    #[test]
    fn password_matches_python_hashlib_scrypt() {
        let salt = hex::decode("00112233445566778899aabbccddeeff").unwrap();
        assert_eq!(hex::encode(derive_password("password",&salt).unwrap()),"55d1c82c2e3bbd832080d56838f4c89d1e724531f1077da8660fbd2d38db62952c9f844ef21df1d9398ea7b8b673681f7218412853b5dbc1ae21f5206431ab72");
    }
    #[test]
    fn register_login_and_expired_session() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("db2-rust-auth-{unique}.sqlite"));
        {
            let db = Connection::open(&path).unwrap();
            db.execute_batch("CREATE TABLE accounts(id INTEGER PRIMARY KEY,name TEXT UNIQUE NOT NULL,salt TEXT NOT NULL,password TEXT NOT NULL); CREATE TABLE sessions(token TEXT PRIMARY KEY,account INTEGER REFERENCES accounts(id),expires INTEGER NOT NULL)").unwrap();
        }
        let db = AccountStore::open(&path).unwrap();
        assert!(matches!(
            db.register("ab", "password"),
            Err(AuthError::InvalidCredentials)
        ));
        db.register("người chơi", "mậtkhẩu").unwrap();
        assert!(matches!(
            db.register("người chơi", "mậtkhẩu"),
            Err(AuthError::DuplicateName)
        ));
        assert!(db.login("người chơi", "sai").unwrap().is_none());
        let (id, token) = db.login("người chơi", "mậtkhẩu").unwrap().unwrap();
        assert_eq!(db.account(&token).unwrap(), Some(id));
        db.conn
            .execute("UPDATE sessions SET expires=0", [])
            .unwrap();
        assert_eq!(db.account(&token).unwrap(), None);
        drop(db);
        std::fs::remove_file(&path).unwrap();
        assert!(AccountStore::open(&path).is_err());
    }
}
