//! Who may come in: accounts, browsers, Macs, and one-time tickets. Each account has its own folder and its own archive.
use crate::{auth, store};
use anyhow::Result;
use imessage_database::rusqlite::{Connection, OptionalExtension, Row, params};
use std::path::{Path, PathBuf};

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS users(
  id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL UNIQUE COLLATE NOCASE, email TEXT UNIQUE COLLATE NOCASE,
  password TEXT NOT NULL, admin INTEGER NOT NULL, lang TEXT NOT NULL, created INTEGER NOT NULL, sso TEXT);
CREATE TABLE IF NOT EXISTS sessions(hash TEXT PRIMARY KEY, user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, created INTEGER NOT NULL, seen INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS devices(hash TEXT PRIMARY KEY, user INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, name TEXT NOT NULL, created INTEGER NOT NULL, seen INTEGER NOT NULL,
  sent INTEGER NOT NULL DEFAULT 0, warned INTEGER NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS tickets(hash TEXT PRIMARY KEY, user INTEGER REFERENCES users(id) ON DELETE CASCADE, email TEXT, until INTEGER NOT NULL);
";

/// Who is asking. `device` is set when it is a Mac.
#[derive(Clone)]
pub struct Me {
    pub user: i64,
    pub admin: bool,
    pub device: String,
}

pub struct User {
    pub id: i64,
    pub name: String,
    pub email: Option<String>,
    pub password: String,
    pub admin: bool,
    pub lang: String,
    /// Issuer and subject given by single sign-on.
    pub sso: Option<String>,
}

const USER: &str = "SELECT id,name,email,password,admin,lang,sso FROM users";
fn user(r: &Row) -> imessage_database::rusqlite::Result<User> {
    Ok(User {
        id: r.get(0)?,
        name: r.get(1)?,
        email: r.get(2)?,
        password: r.get(3)?,
        admin: r.get(4)?,
        lang: r.get(5)?,
        sso: r.get(6)?,
    })
}

pub fn folder(dir: &Path, user: i64) -> PathBuf {
    dir.join("users").join(user.to_string())
}

pub fn open(path: &Path) -> Result<Connection> {
    let db = Connection::open(path)?;
    db.pragma_update(None, "journal_mode", "WAL")?;
    db.pragma_update(None, "foreign_keys", true)?;
    db.execute_batch(SCHEMA)?;
    // version 0.2 did not note when a Mac had last sent its messages
    if !db.prepare("SELECT 1 FROM pragma_table_info('devices') WHERE name='sent'")?.exists([])? {
        db.execute_batch("BEGIN; ALTER TABLE devices ADD COLUMN sent INTEGER NOT NULL DEFAULT 0; ALTER TABLE devices ADD COLUMN warned INTEGER NOT NULL DEFAULT 0; UPDATE devices SET sent=seen; COMMIT;")?;
    }
    // version 0.3 had no single sign-on
    if db.prepare("SELECT sso FROM users").is_err() {
        db.execute("ALTER TABLE users ADD COLUMN sso TEXT", [])?;
    }
    db.execute("CREATE UNIQUE INDEX IF NOT EXISTS users_sso ON users(sso)", [])?;
    db.execute_batch(crate::push::SCHEMA)?;
    Ok(db)
}

pub fn count(db: &Connection) -> Result<i64> {
    Ok(db.query_row("SELECT count(*) FROM users", [], |r| r.get(0))?)
}

pub fn by_id(db: &Connection, id: i64) -> Result<Option<User>> {
    Ok(db.query_row(&format!("{USER} WHERE id=?1"), [id], user).optional()?)
}

/// By name or e-mail. With a single account there is nothing to choose, and an empty name is fine.
pub fn find(db: &Connection, who: &str) -> Result<Option<User>> {
    let who = who.trim();
    if who.is_empty() {
        return if count(db)? == 1 {
            Ok(db.query_row(USER, [], user).optional()?)
        } else {
            Ok(None)
        };
    }
    Ok(db.query_row(&format!("{USER} WHERE name=?1 OR email=?1"), [who], user).optional()?)
}

pub fn good_name(name: &str) -> bool {
    (1..=40).contains(&name.chars().count()) && name.trim() == name && !name.contains(|c: char| c == '@' || c.is_control())
}

pub fn taken(db: &Connection, name: &str, email: Option<&str>, except: i64) -> Result<bool> {
    Ok(db.query_row(
        "SELECT count(*) FROM users WHERE id<>?3 AND (name=?1 OR email=?2)",
        params![name, email, except],
        |r| r.get::<_, i64>(0),
    )? > 0)
}

/// Without a password, single sign-on is the only way in.
pub fn add(db: &Connection, name: &str, email: Option<&str>, password: Option<&str>, lang: &str, now: i64) -> Result<i64> {
    let admin = count(db)? == 0;
    db.execute(
        "INSERT INTO users(name,email,password,admin,lang,created) VALUES(?1,?2,?3,?4,?5,?6)",
        params![name, email, password.map(auth::hash).transpose()?.unwrap_or_default(), admin, lang, now],
    )?;
    Ok(db.last_insert_rowid())
}

pub fn set_password(db: &Connection, user: i64, password: &str, keep: &str) -> Result<()> {
    db.execute("UPDATE users SET password=?2 WHERE id=?1", params![user, auth::hash(password)?])?;
    db.execute("DELETE FROM sessions WHERE user=?1 AND hash<>?2", params![user, auth::digest(keep)])?;
    db.execute("DELETE FROM tickets WHERE user=?1", [user])?;
    Ok(())
}

pub fn open_session(db: &Connection, user: i64, now: i64) -> Result<String> {
    let token = auth::token();
    db.execute("DELETE FROM sessions WHERE seen < ?1", [now - auth::SESSION_SECONDS])?;
    db.execute("INSERT INTO sessions VALUES(?1,?2,?3,?3)", params![auth::digest(&token), user, now])?;
    Ok(token)
}

/// `table` is sessions or devices. Also notes when it was last seen.
pub fn who(db: &Connection, table: &str, token: &str, now: i64) -> Result<Option<Me>> {
    let (hash, limit) = (auth::digest(token), if table == "sessions" { now - auth::SESSION_SECONDS } else { 0 });
    if db.execute(&format!("UPDATE {table} SET seen=?2 WHERE hash=?1 AND seen>=?3"), params![hash, now, limit])? != 1 {
        return Ok(None);
    }
    let device = if table == "devices" { hash[..16].to_string() } else { String::new() };
    let sql = format!("SELECT u.id, u.admin FROM {table} t JOIN users u ON u.id=t.user WHERE t.hash=?1");
    Ok(db
        .query_row(&sql, [hash], |r| {
            Ok(Me {
                user: r.get(0)?,
                admin: r.get(1)?,
                device,
            })
        })
        .optional()?)
}

/// Who comes back from single sign-on.
pub struct Guest {
    pub key: String,
    /// Only when the provider says that it was checked.
    pub email: Option<String>,
    pub name: Option<String>,
}

/// The account of this person: the one already linked, the one with the same address, or a new one when there is an invitation.
/// `link` is the account that asked to be linked, from its settings.
pub fn welcome(db: &Connection, g: &Guest, link: Option<i64>, invitation: Option<&str>, lang: &str, now: i64) -> Result<Result<i64, &'static str>> {
    let known = db.query_row(&format!("{USER} WHERE sso=?1"), [&g.key], user).optional()?;
    if let Some(id) = link {
        return Ok(match known {
            Some(u) if u.id != id => Err("taken"),
            _ => {
                db.execute("UPDATE users SET sso=?2 WHERE id=?1", params![id, g.key])?;
                Ok(id)
            }
        });
    }
    if let Some(u) = known {
        return Ok(Ok(u.id));
    }
    if let Some(mail) = &g.email
        && let Some(u) = db.query_row(&format!("{USER} WHERE email=?1"), [mail], user).optional()?
    {
        if u.sso.is_some() {
            return Ok(Err("taken"));
        }
        db.execute("UPDATE users SET sso=?2 WHERE id=?1", params![u.id, g.key])?;
        return Ok(Ok(u.id));
    }
    let Some(secret) = invitation else { return Ok(Err("unknown")) };
    if !matches!(read_ticket(db, secret, now)?, Some((None, _))) {
        return Ok(Err("ticket"));
    }
    let base: String = g
        .name
        .as_deref()
        .unwrap_or("")
        .split('@')
        .next()
        .unwrap_or("")
        .chars()
        .filter(|c| !c.is_control())
        .take(30)
        .collect();
    let base = Some(base.trim()).filter(|b| !b.is_empty()).unwrap_or("user");
    let mut name = base.to_string();
    for n in 2.. {
        if !taken(db, &name, None, 0)? {
            break;
        }
        name = format!("{base} {n}");
    }
    let id = add(db, &name, g.email.as_deref(), None, lang, now)?;
    db.execute("UPDATE users SET sso=?2 WHERE id=?1", params![id, g.key])?;
    use_ticket(db, secret)?;
    Ok(Ok(id))
}

/// A Mac has sent its messages: it is not silent any more.
pub fn sent(db: &Connection, me: &Me, now: i64) -> Result<()> {
    db.execute(
        "UPDATE devices SET sent=?3, warned=0 WHERE user=?1 AND substr(hash,1,16)=?2",
        params![me.user, me.device, now],
    )?;
    Ok(())
}

pub const SILENCE: i64 = 3 * 86400;
pub struct Silent {
    pub hash: String,
    pub name: String,
    pub email: String,
    pub lang: String,
    pub days: i64,
}
/// Macs that have sent nothing for three days, and whose owner was not told yet.
pub fn silent(db: &Connection, now: i64) -> Result<Vec<Silent>> {
    Ok(db
        .prepare("SELECT d.hash, d.name, u.email, u.lang, (?1-d.sent)/86400 FROM devices d JOIN users u ON u.id=d.user WHERE d.warned=0 AND d.sent<=?1-?2 AND u.email IS NOT NULL")?
        .query_map([now, SILENCE], |r| Ok(Silent { hash: r.get(0)?, name: r.get(1)?, email: r.get(2)?, lang: r.get(3)?, days: r.get(4)? }))?
        .collect::<std::result::Result<_, _>>()?)
}
pub fn warned(db: &Connection, hash: &str) -> Result<()> {
    db.execute("UPDATE devices SET warned=1 WHERE hash=?1", [hash])?;
    Ok(())
}

/// A ticket opens the door once: to create an account, or to choose a new password when it names one.
pub fn ticket(db: &Connection, secret: &str, user: Option<i64>, email: Option<&str>, until: i64) -> Result<()> {
    if user.is_some() {
        db.execute("DELETE FROM tickets WHERE user=?1", [user])?;
    }
    db.execute(
        "INSERT OR REPLACE INTO tickets VALUES(?1,?2,?3,?4)",
        params![auth::digest(secret), user, email, until],
    )?;
    Ok(())
}

pub fn read_ticket(db: &Connection, secret: &str, now: i64) -> Result<Option<(Option<i64>, Option<String>)>> {
    db.execute("DELETE FROM tickets WHERE until < ?1", [now])?;
    // typed codes are short and upper case, links are long and lower case
    let secret = if secret.len() == 64 { secret.to_string() } else { auth::clean_code(secret) };
    Ok(db
        .query_row("SELECT user,email FROM tickets WHERE hash=?1", [auth::digest(&secret)], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?)
}

pub fn use_ticket(db: &Connection, secret: &str) -> Result<()> {
    db.execute(
        "DELETE FROM tickets WHERE hash IN (?1,?2)",
        params![auth::digest(secret), auth::digest(&auth::clean_code(secret))],
    )?;
    Ok(())
}

/// Version 0.1 had a single owner and a single folder. Everything moves to the first account.
pub fn migrate(dir: &Path, db: &mut Connection, now: i64) -> Result<()> {
    let old = dir.join("archive.db");
    if !old.exists() {
        return Ok(());
    }
    let mut archive = store::open(&old)?;
    let Some(password) = store::get(&archive, "password")? else {
        // never set up: nothing worth moving
        drop(archive);
        for f in ["archive.db", "archive.db-wal", "archive.db-shm"] {
            let _ = std::fs::remove_file(dir.join(f));
        }
        return Ok(());
    };
    let devices: Vec<(String, String, i64, i64)> = archive
        .prepare("SELECT hash,name,created,seen FROM devices ORDER BY seen")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<std::result::Result<_, _>>()?;
    let sessions: Vec<(String, i64, i64)> = archive
        .prepare("SELECT hash,created,seen FROM sessions")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<std::result::Result<_, _>>()?;

    let tx = db.transaction()?;
    tx.execute(
        "INSERT OR IGNORE INTO users(id,name,password,admin,lang,created) VALUES(1,'admin',?1,1,'fr',?2)",
        params![password, now],
    )?;
    for (h, n, c, s) in &devices {
        tx.execute(
            "INSERT OR IGNORE INTO devices(hash,user,name,created,seen,sent) VALUES(?1,1,?2,?3,?4,?4)",
            params![h, n, c, s],
        )?;
    }
    for (h, c, s) in sessions {
        tx.execute("INSERT OR IGNORE INTO sessions VALUES(?1,1,?2,?3)", params![h, c, s])?;
    }
    tx.commit()?;

    let home = folder(dir, 1);
    std::fs::create_dir_all(&home)?;
    if let Some((hash, ..)) = devices.last() {
        let tx = archive.transaction()?;
        tx.execute(
            "INSERT OR IGNORE INTO present SELECT ?1, guid FROM messages WHERE deleted IS NULL",
            [&hash[..16]],
        )?;
        tx.commit()?;
        let _ = std::fs::rename(dir.join("chat.db"), home.join(format!("chat-{}.db", &hash[..16])));
    }
    archive.execute_batch("DROP TABLE sessions; DROP TABLE devices; DELETE FROM meta WHERE key IN ('password','setup'); PRAGMA wal_checkpoint(TRUNCATE);")?;
    drop(archive);
    if dir.join("files").exists() {
        std::fs::rename(dir.join("files"), home.join("files"))?;
    }
    let _ = std::fs::remove_dir_all(dir.join("inbox"));
    // last, so that an interrupted move starts again
    std::fs::rename(&old, home.join("archive.db"))?;
    println!("moved to accounts: the first one is called admin");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn people() {
        let db = open(Path::new(":memory:")).unwrap();
        let a = add(&db, "Camille", Some("camille@example.com"), Some("correct horse"), "fr", 1).unwrap();
        assert!(find(&db, "").unwrap().unwrap().admin);
        let b = add(&db, "Hugo", None, Some("battery staple"), "en", 1).unwrap();
        assert!(!by_id(&db, b).unwrap().unwrap().admin && find(&db, "").unwrap().is_none());
        assert_eq!(find(&db, "CAMILLE@example.com").unwrap().unwrap().id, a);
        assert!(taken(&db, "hugo", None, a).unwrap() && !taken(&db, "hugo", None, b).unwrap());
        assert!(!good_name("a@b") && !good_name("") && !good_name(" a") && good_name("Inès"));
    }

    #[test]
    fn tickets_work_once_and_expire() {
        let db = open(Path::new(":memory:")).unwrap();
        let (a, link, code) = (add(&db, "a", None, Some("xxxxxxxx"), "fr", 1).unwrap(), auth::token(), auth::code());
        ticket(&db, &link, None, Some("x@example.com"), 100).unwrap();
        ticket(&db, &code, Some(a), None, 100).unwrap();
        assert_eq!(read_ticket(&db, &link, 50).unwrap().unwrap().1.unwrap(), "x@example.com");
        assert_eq!(
            read_ticket(&db, &format!("{}-{}", code[..4].to_lowercase(), &code[4..]), 50)
                .unwrap()
                .unwrap()
                .0,
            Some(a)
        );
        use_ticket(&db, &link).unwrap();
        assert!(read_ticket(&db, &link, 50).unwrap().is_none());
        assert!(read_ticket(&db, &code, 101).unwrap().is_none());
    }

    #[test]
    fn single_sign_on() {
        let db = open(Path::new(":memory:")).unwrap();
        let a = add(&db, "Camille", Some("camille@example.com"), Some("xxxxxxxx"), "fr", 1).unwrap();
        let guest = |key: &str, email: Option<&str>| Guest {
            key: key.into(),
            email: email.map(String::from),
            name: Some("Camille".into()),
        };
        // an address that was not checked opens nothing
        assert_eq!(welcome(&db, &guest("i 1", None), None, None, "fr", 1).unwrap(), Err("unknown"));
        assert_eq!(welcome(&db, &guest("i 1", Some("Camille@example.com")), None, None, "fr", 1).unwrap(), Ok(a));
        // linked now, whatever becomes of the address; and nobody else can take it over
        assert_eq!(welcome(&db, &guest("i 1", None), None, None, "fr", 1).unwrap(), Ok(a));
        assert_eq!(
            welcome(&db, &guest("i 2", Some("camille@example.com")), None, None, "fr", 1).unwrap(),
            Err("taken")
        );
        let (link, reset) = (auth::token(), auth::token());
        ticket(&db, &link, None, None, 100).unwrap();
        ticket(&db, &reset, Some(a), None, 100).unwrap();
        assert_eq!(welcome(&db, &guest("i 3", None), None, Some(&reset), "fr", 1).unwrap(), Err("ticket"));
        let b = welcome(&db, &guest("i 3", Some("b@example.com")), None, Some(&link), "fr", 1).unwrap().unwrap();
        let u = by_id(&db, b).unwrap().unwrap();
        assert!(u.name == "Camille 2" && !u.admin && !auth::check_password(&u.password, ""));
        assert_eq!(welcome(&db, &guest("i 4", None), None, Some(&link), "fr", 1).unwrap(), Err("ticket"));
        assert_eq!(welcome(&db, &guest("i 1", None), Some(b), None, "fr", 1).unwrap(), Err("taken"));
        assert_eq!(welcome(&db, &guest("i 5", None), Some(b), None, "fr", 1).unwrap(), Ok(b));
    }

    #[test]
    fn removing_someone_closes_their_doors() {
        let db = open(Path::new(":memory:")).unwrap();
        let (a, b) = (
            add(&db, "a", None, Some("xxxxxxxx"), "fr", 1).unwrap(),
            add(&db, "b", None, Some("xxxxxxxx"), "fr", 1).unwrap(),
        );
        let (sa, sb) = (open_session(&db, a, 5).unwrap(), open_session(&db, b, 5).unwrap());
        assert_eq!(who(&db, "sessions", &sb, 6).unwrap().unwrap().user, b);
        db.execute("DELETE FROM users WHERE id=?1", [b]).unwrap();
        assert!(who(&db, "sessions", &sb, 7).unwrap().is_none() && who(&db, "sessions", &sa, 7).unwrap().is_some());
        set_password(&db, a, "yyyyyyyy", "").unwrap();
        assert!(who(&db, "sessions", &sa, 7).unwrap().is_none());
    }

    #[test]
    fn one_word_for_each_silence() {
        let path = std::env::temp_dir().join(format!("imwassage-silence-{}.db", std::process::id()));
        // as version 0.2 left it
        let old = Connection::open(&path).unwrap();
        old.execute_batch(&SCHEMA.replace(",\n  sent INTEGER NOT NULL DEFAULT 0, warned INTEGER NOT NULL DEFAULT 0", ""))
            .unwrap();
        let (a, b) = (
            add(&old, "a", Some("a@example.com"), Some("xxxxxxxx"), "fr", 1).unwrap(),
            add(&old, "b", None, Some("xxxxxxxx"), "en", 1).unwrap(),
        );
        for (h, u) in [("a".repeat(64), a), ("b".repeat(64), b)] {
            old.execute("INSERT INTO devices VALUES(?1,?2,'Mac',1,1000)", params![h, u]).unwrap();
        }
        drop(old);
        let db = open(&path).unwrap();
        assert!(silent(&db, 1000 + SILENCE - 1).unwrap().is_empty());
        let s = silent(&db, 1000 + SILENCE).unwrap();
        // the other one has no address
        assert_eq!((s.len(), s[0].days, s[0].email.as_str()), (1, 3, "a@example.com"));
        warned(&db, &s[0].hash).unwrap();
        assert!(silent(&db, 9 * SILENCE).unwrap().is_empty());
        sent(
            &db,
            &Me {
                user: a,
                admin: true,
                device: "a".repeat(16),
            },
            9 * SILENCE,
        )
        .unwrap();
        assert!(silent(&db, 9 * SILENCE + 5).unwrap().is_empty());
        assert_eq!(silent(&db, 10 * SILENCE).unwrap().len(), 1);
        drop(db);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn from_the_first_version() {
        let dir = std::env::temp_dir().join(format!("imwassage-move-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("files/aa")).unwrap();
        let old = store::open(&dir.join("archive.db")).unwrap();
        old.execute_batch("CREATE TABLE sessions(hash,created,seen); CREATE TABLE devices(hash,name,created,seen);")
            .unwrap();
        store::set(&old, "password", &auth::hash("correct horse").unwrap()).unwrap();
        let mac = auth::token();
        old.execute("INSERT INTO devices VALUES(?1,'Mac',1,2)", [auth::digest(&mac)]).unwrap();
        old.execute("INSERT INTO messages VALUES('M',1,1,1,NULL,NULL,NULL,0,'','{}',NULL)", []).unwrap();
        drop(old);
        std::fs::write(dir.join("chat.db"), "x").unwrap();
        let mut db = open(&dir.join("accounts.db")).unwrap();
        migrate(&dir, &mut db, 9).unwrap();
        migrate(&dir, &mut db, 9).unwrap();
        let me = who(&db, "devices", &mac, 9).unwrap().unwrap();
        assert!(me.admin && auth::check_password(&find(&db, "").unwrap().unwrap().password, "correct horse"));
        let home = folder(&dir, me.user);
        assert!(home.join("files/aa").exists() && home.join(format!("chat-{}.db", me.device)).exists() && !dir.join("archive.db").exists());
        let n: i64 = store::open(&home.join("archive.db"))
            .unwrap()
            .query_row("SELECT count(*) FROM present WHERE device=?1", [me.device], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
