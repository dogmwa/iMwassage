//! Password, browser sessions, and the tokens given to Macs.
use crate::store;
use anyhow::{Result, anyhow};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use imessage_database::rusqlite::{Connection, params};
use rand::{Rng, TryRngCore, rngs::OsRng};
use sha2::{Digest, Sha256};

pub const SESSION_SECONDS: i64 = 60 * 86400;

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Tokens are long and random, so a plain hash is enough to keep them out of the database.
pub fn digest(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

pub fn token() -> String {
    let mut bytes = [0u8; 32];
    OsRng.try_fill_bytes(&mut bytes).expect("no randomness");
    hex(&bytes)
}

/// Short code to type by hand. No letter or digit that looks like another one.
pub fn code() -> String {
    const SET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
    let mut rng = OsRng.unwrap_err();
    (0..8).map(|_| SET[rng.random_range(0..SET.len())] as char).collect()
}

/// What people type: spaces, dashes and lower case do not matter.
pub fn clean_code(code: &str) -> String {
    code.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_uppercase()
}

pub fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |x, (a, b)| x | (a ^ b)) == 0
}

pub fn set_password(db: &Connection, password: &str) -> Result<()> {
    let mut salt = [0u8; 16];
    OsRng.try_fill_bytes(&mut salt)?;
    let salt = SaltString::encode_b64(&salt).map_err(|e| anyhow!("{e}"))?;
    let hash = Argon2::default().hash_password(password.as_bytes(), &salt).map_err(|e| anyhow!("{e}"))?;
    store::set(db, "password", &hash.to_string())
}

pub fn check_password(hash: &str, password: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|h| Argon2::default().verify_password(password.as_bytes(), &h).is_ok())
}

pub fn open_session(db: &Connection, now: i64) -> Result<String> {
    let token = token();
    db.execute("DELETE FROM sessions WHERE seen < ?1", [now - SESSION_SECONDS])?;
    db.execute("INSERT INTO sessions VALUES(?1,?2,?2)", params![digest(&token), now])?;
    Ok(token)
}

pub fn valid(db: &Connection, table: &str, token: &str, now: i64) -> bool {
    let limit = if table == "sessions" { now - SESSION_SECONDS } else { 0 };
    db.execute(&format!("UPDATE {table} SET seen=?2 WHERE hash=?1 AND seen>=?3"), params![digest(token), now, limit])
        .is_ok_and(|n| n == 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn codes() {
        let c = code();
        assert_eq!(c.len(), 8);
        assert_eq!(clean_code(&format!("{}-{} ", &c[..4].to_lowercase(), &c[4..])), c);
        assert!(same("abc", "abc") && !same("abc", "abd") && !same("abc", "ab"));
    }
    #[test]
    fn password_and_session() {
        let db = store::open(std::path::Path::new(":memory:")).unwrap();
        set_password(&db, "correct horse").unwrap();
        let h = store::get(&db, "password").unwrap().unwrap();
        assert!(check_password(&h, "correct horse") && !check_password(&h, "wrong"));
        let t = open_session(&db, 1000).unwrap();
        assert!(valid(&db, "sessions", &t, 2000));
        assert!(!valid(&db, "devices", &t, 2000));
        assert!(!valid(&db, "sessions", &t, 2000 + SESSION_SECONDS + 1));
    }
}
