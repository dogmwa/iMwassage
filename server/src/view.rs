//! What the web page reads: conversations, messages, search.
use crate::store::address_key;
use anyhow::Result;
use imessage_database::rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, HashMap};

pub struct Contact {
    pub id: String,
    pub name: String,
    pub phones: Vec<String>,
    pub emails: Vec<String>,
    pub birthday: Option<String>,
    pub photo: bool,
}

/// Contacts by address, and conversations grouped by person: SMS and iMessage with someone are one thread.
pub struct Book {
    pub contacts: Vec<Contact>,
    by_address: HashMap<String, usize>,
    pub threads: BTreeMap<i64, Thread>,
}
pub struct Thread {
    pub chats: Vec<i64>,
    pub is_group: bool,
    pub service: String,
    pub name: Option<String>,
    pub address: String,
    pub members: Vec<String>,
    pub photo: Option<String>,
}

impl Book {
    pub fn load(db: &Connection) -> Result<Self> {
        let list = |s: String| serde_json::from_str(&s).unwrap_or_default();
        let contacts: Vec<Contact> = db
            .prepare("SELECT id,name,phones,emails,birthday,photo IS NOT NULL FROM contacts ORDER BY id")?
            .query_map([], |r| {
                Ok(Contact {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    phones: list(r.get(2)?),
                    emails: list(r.get(3)?),
                    birthday: r.get(4)?,
                    photo: r.get(5)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        let mut by_address = HashMap::new();
        for (i, c) in contacts.iter().enumerate() {
            for a in c.phones.iter().chain(&c.emails) {
                by_address.entry(address_key(a)).or_insert(i);
            }
        }
        let mut threads: BTreeMap<i64, Thread> = BTreeMap::new();
        let mut keys: HashMap<String, i64> = HashMap::new();
        let mut stmt = db.prepare("SELECT id,ident,is_group,service,name,members,photo FROM chats ORDER BY id")?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            let (id, ident, is_group): (i64, String, bool) = (r.get(0)?, r.get(1)?, r.get(2)?);
            let mut members: Vec<String> = Vec::new();
            for m in list(r.get(5)?) {
                if !members.contains(&m) {
                    members.push(m);
                }
            }
            let address = if ident.is_empty() {
                members.first().cloned().unwrap_or_default()
            } else {
                ident.clone()
            };
            let key = if is_group {
                format!("g:{ident}")
            } else {
                match by_address.get(&address_key(&address)) {
                    Some(i) => format!("c:{i}"),
                    None => format!("a:{}", address_key(&address)),
                }
            };
            let first = *keys.entry(key).or_insert(id);
            let service: String = r.get::<_, Option<String>>(3)?.unwrap_or_default();
            let thread = threads.entry(first).or_insert(Thread {
                chats: vec![],
                is_group,
                service: service.clone(),
                name: None,
                address,
                members: vec![],
                photo: None,
            });
            thread.chats.push(id);
            thread.name = thread.name.take().or(r.get(4)?);
            thread.photo = thread.photo.take().or(r.get(6)?);
            for m in members {
                if !thread.members.contains(&m) {
                    thread.members.push(m);
                }
            }
        }
        Ok(Self { contacts, by_address, threads })
    }

    pub fn person(&self, address: &str) -> Option<&Contact> {
        self.by_address.get(&address_key(address)).map(|i| &self.contacts[*i])
    }

    fn who(&self, address: &str) -> Json {
        match self.person(address) {
            Some(c) => json!({"name": c.name, "contact": c.photo.then_some(&c.id)}),
            None => json!({"name": pretty(address), "unknown": true}),
        }
    }
}

/// +33639980412 reads better as +33 6 39 98 04 12. Other countries stay as they are.
pub fn pretty(address: &str) -> String {
    match address.strip_prefix("+33") {
        Some(n) if n.len() == 9 && n.bytes().all(|b| b.is_ascii_digit()) => {
            format!("+33 {} {} {} {} {}", &n[..1], &n[1..3], &n[3..5], &n[5..7], &n[7..])
        }
        _ => address.to_string(),
    }
}

#[derive(Default, serde::Deserialize)]
pub struct Page {
    pub before: Option<i64>,
    pub limit: Option<i64>,
    pub from: Option<i64>,
    #[serde(default)]
    pub media: bool,
}

/// The message someone answered to, in short.
fn quote(db: &Connection, book: &Book, guid: &str) -> Result<Json> {
    let found = db
        .prepare_cached("SELECT me, sender, text, data FROM messages WHERE guid=?1")?
        .query_row([guid], |r| {
            Ok((
                r.get::<_, bool>(0)?,
                r.get::<_, Option<String>>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
            ))
        })
        .optional()?;
    let Some((me, sender, text, data)) = found else { return Ok(Json::Null) };
    let data: Json = serde_json::from_str(&data)?;
    let first = &data["parts"][0];
    let file = first["id"].as_str().map(|g| file(db, g)).transpose()?;
    Ok(json!({"id": guid, "me": me, "who": sender.map(|s| book.who(&s)), "text": text.chars().take(200).collect::<String>(), "kind": first["k"], "file": file}))
}

fn marks(n: usize) -> String {
    vec!["?"; n].join(",")
}

pub fn conversations(db: &Connection, book: &Book) -> Result<Json> {
    // one pass over the last message of each chat is enough
    let mut last: HashMap<i64, (i64, bool, String, String)> = HashMap::new();
    let mut unread: HashMap<i64, i64> = HashMap::new();
    let mut deleted: HashMap<i64, i64> = HashMap::new();
    let mut stmt = db.prepare("SELECT chat, max(date), me, text, data FROM messages WHERE data NOT LIKE '%\"k\":\"note\"%' GROUP BY chat")?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        last.insert(r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?));
    }
    let mut stmt = db.prepare("SELECT chat, sum(unread AND deleted IS NULL), sum(deleted IS NOT NULL) FROM messages GROUP BY chat")?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        unread.insert(r.get(0)?, r.get(1)?);
        deleted.insert(r.get(0)?, r.get(2)?);
    }
    let looks: HashMap<i64, String> = db
        .prepare("SELECT chat, background FROM looks")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut out = Vec::new();
    for (id, t) in &book.threads {
        let Some((date, me, text, data)) = t.chats.iter().filter_map(|c| last.get(c)).max_by_key(|l| l.0) else {
            continue;
        };
        let data: Json = serde_json::from_str(data)?;
        let person = if t.is_group { None } else { book.person(&t.address) };
        let members: Vec<Json> = if t.is_group {
            t.members.iter().map(|m| book.who(m)).collect()
        } else {
            vec![]
        };
        let name = match (&t.name, person) {
            (Some(n), _) if t.is_group => Some(n.clone()),
            (_, Some(c)) => Some(c.name.clone()),
            _ if t.is_group => None,
            _ => Some(pretty(&t.address)),
        };
        out.push(json!({
            "id": id,
            "name": name,
            "group": t.is_group,
            "members": members,
            "unknown": !t.is_group && person.is_none(),
            "contact": person.and_then(|c| c.photo.then_some(&c.id)),
            "photo": t.photo,
            "sms": t.service != "iMessage",
            "phone": person.and_then(|c| c.phones.first()).cloned().or_else(|| (!t.is_group && t.address.starts_with('+')).then(|| pretty(&t.address))),
            "email": person.and_then(|c| c.emails.first()),
            "birthday": person.and_then(|c| c.birthday.as_ref()),
            "unread": t.chats.iter().filter_map(|c| unread.get(c)).sum::<i64>(),
            "deleted": t.chats.iter().filter_map(|c| deleted.get(c)).sum::<i64>(),
            "background": looks.get(id),
            "last": {"date": date, "me": me, "text": text, "kind": data["parts"].as_array().and_then(|p| p.last()).map(|p| p["k"].clone()),
                     "file": data["parts"].as_array().and_then(|p| p.last()).and_then(|p| p["id"].as_str()).map(|g| file(db, g)).transpose()?},
        }));
    }
    out.sort_by_key(|c| std::cmp::Reverse(c["last"]["date"].as_i64()));
    Ok(Json::Array(out))
}

pub fn file(db: &Connection, guid: &str) -> Result<Json> {
    let found = db
        .prepare_cached("SELECT name,mime,size,sticker,have,preview,width,height,seconds,bars FROM files WHERE guid=?1")?
        .query_row([guid], |r| {
            Ok(json!({
                "id": guid, "name": r.get::<_, Option<String>>(0)?, "mime": r.get::<_, Option<String>>(1)?,
                "size": r.get::<_, i64>(2)?, "sticker": r.get::<_, bool>(3)?, "have": r.get::<_, i64>(4)? == 1,
                "preview": r.get::<_, Option<String>>(5)?, "w": r.get::<_, Option<i64>>(6)?, "h": r.get::<_, Option<i64>>(7)?,
                "seconds": r.get::<_, Option<f64>>(8)?, "bars": r.get::<_, Option<String>>(9)?,
            }))
        })
        .optional()?;
    Ok(found.unwrap_or_else(|| json!({"id": guid, "have": false, "size": 0})))
}

/// A page of messages, oldest first. `before` is the date of the oldest one already shown.
/// `from` asks for everything since a date, to land on a search result. `media` keeps photos, files and links only.
pub fn messages(db: &Connection, book: &Book, thread: i64, page: &Page) -> Result<Option<Json>> {
    let Some(t) = book.threads.get(&thread) else { return Ok(None) };
    let (chats, before) = (marks(t.chats.len()), page.before.unwrap_or(i64::MAX));
    let limit = match page.from {
        Some(from) => {
            let args = params_from_iter(t.chats.iter().copied().chain([from]));
            let n: i64 = db.query_row(&format!("SELECT count(*) FROM messages WHERE chat IN ({chats}) AND date >= ?"), args, |r| {
                r.get(0)
            })?;
            (n + 20).min(3000)
        }
        None => page.limit.unwrap_or(80).clamp(1, if page.media { 5000 } else { 500 }),
    };
    let only = if page.media {
        "AND (data LIKE '%\"k\":\"file\"%' OR data LIKE '%\"k\":\"link\"%')"
    } else {
        ""
    };
    let sql = format!(
        "SELECT guid,date,me,sender,service,read_at,data,deleted FROM messages WHERE chat IN ({chats}) AND date < ? {only} ORDER BY date DESC, rowid DESC LIMIT ?"
    );
    let mut args = t.chats.clone();
    args.extend([before, limit]);
    let mut stmt = db.prepare(&sql)?;
    let mut rows = stmt.query(params_from_iter(args))?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let guid: String = r.get(0)?;
        let sender: Option<String> = r.get(3)?;
        let mut data: Json = serde_json::from_str(&r.get::<_, String>(6)?)?;
        for part in data["parts"].as_array_mut().into_iter().flatten() {
            if let Some(id) = part["id"].as_str() {
                part["file"] = file(db, id)?;
            }
            if let Some(ids) = part["files"].as_array() {
                part["files"] = ids.iter().filter_map(Json::as_str).map(|g| file(db, g)).collect::<Result<_>>()?;
            }
            if let Some(w) = part["who"].as_str() {
                part["who"] = book.who(w);
            }
        }
        let reactions: Vec<Json> = db
            .prepare_cached("SELECT part, me, sender, kind FROM reactions WHERE target=?1 ORDER BY rowid")?
            .query_map([&guid], |r| {
                let me: bool = r.get(1)?;
                let who = if me { Json::Null } else { book.who(&r.get::<_, String>(2)?) };
                Ok(json!({"part": r.get::<_, i64>(0)?, "me": me, "who": who, "kind": r.get::<_, String>(3)?}))
            })?
            .collect::<Result<_, _>>()?;
        out.push(json!({
            "id": guid, "date": r.get::<_, i64>(1)?, "me": r.get::<_, bool>(2)?,
            "who": sender.as_deref().filter(|_| t.is_group).map(|s| book.who(s)),
            "sms": r.get::<_, Option<String>>(4)?.is_some_and(|s| s != "iMessage"),
            "read": r.get::<_, Option<i64>>(5)?, "deleted": r.get::<_, Option<i64>>(7)?,
            "parts": data["parts"], "effect": data["effect"], "reply": data["reply"].as_str().map(|g| quote(db, book, g)).transpose()?, "reactions": reactions,
        }));
    }
    out.reverse();
    Ok(Some(json!({"messages": out, "more": out.len() as i64 == limit})))
}

/// The newest match of each conversation.
pub fn search(db: &Connection, book: &Book, words: &str) -> Result<Json> {
    let like = format!("%{}%", words.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
    let mut stmt = db.prepare("SELECT chat, max(date), text FROM messages WHERE text LIKE ?1 ESCAPE '\\' GROUP BY chat")?;
    let hits: HashMap<i64, (i64, String)> = stmt
        .query_map(params![like], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?
        .collect::<Result<_, _>>()?;
    let mut out = serde_json::Map::new();
    for (id, t) in &book.threads {
        if let Some((date, text)) = t.chats.iter().filter_map(|c| hits.get(c)).max_by_key(|h| h.0) {
            out.insert(id.to_string(), json!({"date": date, "text": text}));
        }
    }
    Ok(Json::Object(out))
}
