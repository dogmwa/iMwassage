//! The archive of one account: one SQLite file that only grows. A message that disappears from the Mac stays here, marked as deleted.
use anyhow::Result;
use imessage_database::rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS chats(
  id INTEGER PRIMARY KEY, guid TEXT UNIQUE NOT NULL, ident TEXT NOT NULL, is_group INTEGER NOT NULL,
  service TEXT, name TEXT, members TEXT NOT NULL, photo TEXT);
CREATE TABLE IF NOT EXISTS messages(
  guid TEXT PRIMARY KEY, chat INTEGER NOT NULL, date INTEGER NOT NULL, me INTEGER NOT NULL, sender TEXT,
  service TEXT, read_at INTEGER, unread INTEGER NOT NULL, text TEXT NOT NULL, data TEXT NOT NULL, deleted INTEGER);
CREATE INDEX IF NOT EXISTS messages_chat ON messages(chat, date);
CREATE TABLE IF NOT EXISTS reactions(
  target TEXT NOT NULL, part INTEGER NOT NULL, me INTEGER NOT NULL, sender TEXT NOT NULL, kind TEXT NOT NULL,
  PRIMARY KEY(target, part, me, sender));
CREATE TABLE IF NOT EXISTS files(
  guid TEXT PRIMARY KEY, name TEXT, mime TEXT, size INTEGER NOT NULL, path TEXT, sticker INTEGER NOT NULL,
  have INTEGER NOT NULL DEFAULT 0, preview TEXT, width INTEGER, height INTEGER, seconds REAL, bars TEXT);
CREATE TABLE IF NOT EXISTS contacts(
  id TEXT PRIMARY KEY, name TEXT NOT NULL, phones TEXT NOT NULL, emails TEXT NOT NULL, birthday TEXT, photo BLOB, device TEXT);
-- what each Mac held the last time
CREATE TABLE IF NOT EXISTS present(device TEXT NOT NULL, guid TEXT NOT NULL, PRIMARY KEY(device, guid)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS looks(chat INTEGER PRIMARY KEY, background TEXT NOT NULL);
";

pub fn open(path: &Path) -> Result<Connection> {
    let db = Connection::open(path)?;
    db.pragma_update(None, "journal_mode", "WAL")?;
    db.pragma_update(None, "synchronous", "NORMAL")?;
    db.execute_batch(SCHEMA)?;
    if db.prepare("SELECT device FROM contacts").is_err() {
        db.execute("ALTER TABLE contacts ADD COLUMN device TEXT", [])?;
    }
    Ok(db)
}

pub fn get(db: &Connection, key: &str) -> Result<Option<String>> {
    Ok(db.query_row("SELECT value FROM meta WHERE key=?1", [key], |r| r.get(0)).optional()?)
}

pub fn set(db: &Connection, key: &str, value: &str) -> Result<()> {
    db.execute("INSERT INTO meta VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=?2", params![key, value])?;
    Ok(())
}

/// Every change of the archive raises this number: the web page reloads when it moves.
pub fn bump(db: &Connection) -> Result<()> {
    let n: i64 = get(db, "version")?.and_then(|v| v.parse().ok()).unwrap_or(0);
    set(db, "version", &(n + 1).to_string())
}

/// Two addresses are the same person when this key is the same: e-mails in lower case, last nine digits of numbers.
pub fn address_key(address: &str) -> String {
    let address = address.trim().to_lowercase();
    if address.contains('@') || address.chars().any(char::is_alphabetic) {
        return address;
    }
    let digits: String = address.chars().filter(char::is_ascii_digit).collect();
    if digits.len() > 9 { digits[digits.len() - 9..].to_string() } else { digits }
}

#[cfg(test)]
mod tests {
    use super::address_key;
    #[test]
    fn same_person() {
        assert_eq!(address_key("+33 6 39 98 04 12"), address_key("06 39 98 04 12"));
        assert_eq!(address_key("Camille@Example.com"), "camille@example.com");
        assert_eq!(address_key("38000"), "38000");
        assert_ne!(address_key("+33 6 39 98 04 12"), address_key("06 39 98 04 13"));
    }
}
