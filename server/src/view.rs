//! What the web page reads: conversations, messages, search.
use crate::store::address_key;
use anyhow::Result;
use imessage_database::rusqlite::{Connection, OptionalExtension, Row, params, params_from_iter};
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
    pub after: Option<i64>,
    /// Lands on a date: a little before it, and what follows.
    pub around: Option<i64>,
    pub limit: Option<i64>,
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

const COLUMNS: &str = "guid,date,me,sender,service,read_at,data,deleted,chat,text";

/// A message as the page draws it. In a group, each one says who wrote it.
fn message(db: &Connection, book: &Book, group: bool, r: &Row) -> Result<Json> {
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
        for option in part["options"].as_array_mut().into_iter().flatten() {
            for w in option["votes"].as_array_mut().into_iter().flatten() {
                *w = book.who(w.as_str().unwrap_or(""));
            }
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
    Ok(json!({
        "id": guid, "date": r.get::<_, i64>(1)?, "me": r.get::<_, bool>(2)?,
        "who": sender.as_deref().filter(|_| group).map(|s| book.who(s)),
        "sms": r.get::<_, Option<String>>(4)?.is_some_and(|s| s != "iMessage"),
        "read": r.get::<_, Option<i64>>(5)?, "deleted": r.get::<_, Option<i64>>(7)?,
        "parts": data["parts"], "effect": data["effect"], "reply": data["reply"].as_str().map(|g| quote(db, book, g)).transpose()?, "reactions": reactions,
    }))
}

/// A page of messages, oldest first. `before` is the date of the oldest one already shown, `after` that of the newest.
/// `more` says that older ones exist, `later` that newer ones do. `media` keeps photos, files and links only.
pub fn messages(db: &Connection, book: &Book, thread: i64, page: &Page) -> Result<Option<Json>> {
    let Some(t) = book.threads.get(&thread) else { return Ok(None) };
    let chats = marks(t.chats.len());
    let only = if page.media {
        "AND (data LIKE '%\"k\":\"file\"%' OR data LIKE '%\"k\":\"link\"%')"
    } else {
        ""
    };
    let read = |side: &str, order: &str, date: i64, limit: i64| -> Result<Vec<Json>> {
        let sql = format!("SELECT {COLUMNS} FROM messages WHERE chat IN ({chats}) AND date {side} ? {only} ORDER BY date {order}, rowid {order} LIMIT ?");
        let mut args = t.chats.clone();
        args.extend([date, limit]);
        let mut stmt = db.prepare(&sql)?;
        let mut rows = stmt.query(params_from_iter(args))?;
        let mut out = Vec::new();
        while let Some(r) = rows.next()? {
            out.push(message(db, book, t.is_group, r)?);
        }
        Ok(out)
    };
    let full = |l: &[Json], limit: i64| l.len() as i64 == limit;
    let limit = page.limit.unwrap_or(80).clamp(1, if page.media { 5000 } else { 500 });
    let (out, more, later) = if let Some(date) = page.around {
        let (mut old, new) = (read("<", "DESC", date, 40)?, read(">=", "ASC", date, limit)?);
        let (more, later) = (full(&old, 40), full(&new, limit));
        old.reverse();
        old.extend(new);
        (old, more, later)
    } else if let Some(date) = page.after {
        let new = read(">=", "ASC", date, limit)?;
        let later = full(&new, limit);
        (new, true, later)
    } else {
        let mut old = read("<", "DESC", page.before.unwrap_or(i64::MAX), limit)?;
        let more = full(&old, limit);
        old.reverse();
        (old, more, false)
    };
    Ok(Some(json!({"messages": out, "more": more, "later": later})))
}

// --- search

/// Letters without accents or capitals, so that "ete" finds "Été", each with its place in the text.
fn plain(text: &str) -> Vec<(char, usize)> {
    use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
    let mut out = Vec::with_capacity(text.len());
    for (i, c) in text.char_indices() {
        if c.is_ascii() {
            out.push((c.to_ascii_lowercase(), i));
        } else if c == '’' {
            out.push(('\'', i));
        } else {
            out.extend(c.nfkd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase).map(|c| (c, i)));
        }
    }
    out
}
fn place(text: &[(char, usize)], word: &[char]) -> Option<usize> {
    text.windows(word.len())
        .position(|w| w.iter().zip(word).all(|(a, b)| a.0 == *b))
        .map(|i| text[i].1)
}

/// The text around the first word found, short enough for a list.
fn excerpt(text: &str, at: usize) -> String {
    let start = if at < 60 {
        0
    } else {
        let from = text.floor_char_boundary(at - 40);
        text[from..at].find(char::is_whitespace).map_or(from, |i| from + i + 1)
    };
    let cut: String = text[start..].chars().take(240).collect();
    format!("{}{cut}", if start > 0 { "…" } else { "" })
}

#[derive(Default, serde::Deserialize)]
#[serde(default)]
pub struct Query {
    pub q: String,
    /// `photos` or `links`.
    pub kind: String,
    /// An address, or `me`.
    pub who: String,
    pub chat: Option<i64>,
    pub from: Option<i64>,
    pub to: Option<i64>,
    pub limit: Option<usize>,
}

/// Messages that match everything asked, newest first. Every word must be there, in any order.
pub fn search(db: &Connection, book: &Book, q: &Query) -> Result<Json> {
    let words: Vec<Vec<char>> = q.q.split_whitespace().map(|w| plain(w).into_iter().map(|c| c.0).collect()).collect();
    let words: Vec<_> = words.into_iter().filter(|w: &Vec<char>| !w.is_empty()).collect();
    let threads: HashMap<i64, i64> = book.threads.iter().flat_map(|(id, t)| t.chats.iter().map(|c| (*c, *id))).collect();
    let limit = q.limit.unwrap_or(40).clamp(1, 200);
    let kind = match q.kind.as_str() {
        "photos" => "AND data LIKE '%\"k\":\"file\"%'",
        "links" => "AND data LIKE '%\"k\":\"link\"%'",
        _ => "",
    };
    let person = |address: &str| match book.by_address.get(&address_key(address)) {
        Some(i) => Err(*i),
        None => Ok(address_key(address)),
    };
    let who = (!q.who.is_empty() && q.who != "me").then(|| person(&q.who));
    let sql = format!(
        "SELECT {COLUMNS} FROM messages WHERE date >= ?1 AND date < ?2 {kind} {} AND data NOT LIKE '%\"k\":\"note\"%' ORDER BY date DESC",
        match q.who.as_str() {
            "me" => "AND me=1",
            "" => "",
            _ => "AND me=0",
        }
    );
    let mut stmt = db.prepare(&sql)?;
    let mut rows = stmt.query(params![q.from.unwrap_or(i64::MIN), q.to.unwrap_or(i64::MAX)])?;
    let mut out = Vec::new();
    while let Some(r) = rows.next()? {
        let Some(thread) = threads.get(&r.get(8)?) else { continue };
        if q.chat.is_some_and(|c| c != *thread) {
            continue;
        }
        let sender: Option<String> = r.get(3)?;
        if who.is_some() && who != sender.as_deref().map(person) {
            continue;
        }
        let text: String = r.get(9)?;
        let mut at = 0;
        if !words.is_empty() {
            let letters = plain(&text);
            let Some(places) = words.iter().map(|w| place(&letters, w)).collect::<Option<Vec<_>>>() else {
                continue;
            };
            at = places.into_iter().min().unwrap_or(0);
        }
        let mut hit = message(db, book, true, r)?;
        if q.kind == "photos" {
            let picture = |p: &Json| {
                let f = &p["file"];
                let mime = f["mime"].as_str().unwrap_or("");
                f["have"] == true && f["sticker"] != true && (mime.starts_with("image/") || mime.starts_with("video/"))
            };
            if !hit["parts"].as_array().is_some_and(|p| p.iter().any(picture)) {
                continue;
            }
        }
        if out.len() == limit {
            return Ok(json!({"hits": out, "more": true}));
        }
        hit["chat"] = json!(thread);
        hit["text"] = json!(excerpt(&text, at));
        out.push(hit);
    }
    Ok(json!({"hits": out, "more": false}))
}

/// Everyone who wrote, the most talkative first.
pub fn people(db: &Connection, book: &Book) -> Result<Json> {
    let mut all: HashMap<String, (String, i64)> = HashMap::new();
    let mut stmt = db.prepare("SELECT sender, count(*) FROM messages WHERE me=0 AND sender IS NOT NULL GROUP BY sender")?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let (address, n): (String, i64) = (r.get(0)?, r.get(1)?);
        let key = book.person(&address).map_or_else(|| address_key(&address), |c| format!("c:{}", c.id));
        all.entry(key).or_insert((address, 0)).1 += n;
    }
    let mut all: Vec<_> = all.into_values().collect();
    all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Ok(all
        .into_iter()
        .map(|(address, _)| {
            let mut w = book.who(&address);
            w["id"] = json!(address);
            w
        })
        .collect())
}

/// What to say about a message that just arrived: the conversation, its name, and a short text.
pub struct News {
    pub thread: i64,
    pub title: String,
    pub who: Option<String>,
    pub text: String,
    /// What it is when there is no text to show: `photo`, `video`, `audio`, `file`, `poll`, `touch` or `other`.
    pub kind: &'static str,
}
pub fn news(db: &Connection, book: &Book, guids: &[String]) -> Result<Vec<News>> {
    let mut out = Vec::new();
    for g in guids {
        let found = db
            .prepare_cached("SELECT chat,sender,text,data FROM messages WHERE guid=?1")?
            .query_row([g], |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })
            .optional()?;
        let Some((chat, sender, text, data)) = found else { continue };
        let Some((id, t)) = book.threads.iter().find(|(_, t)| t.chats.contains(&chat)) else {
            continue;
        };
        let name = |a: &str| book.person(a).map_or_else(|| pretty(a), |c| c.name.clone());
        let who = sender.as_deref().map(name);
        let title = if t.is_group {
            t.name
                .clone()
                .unwrap_or_else(|| t.members.iter().map(|m| name(m)).collect::<Vec<_>>().join(", "))
        } else {
            who.clone().unwrap_or_else(|| name(&t.address))
        };
        let data: Json = serde_json::from_str(&data)?;
        let file = data["parts"].as_array().into_iter().flatten().find_map(|p| p["id"].as_str());
        let mime = file.map(|f| file_mime(db, f)).transpose()?;
        let poll = data["parts"][0]["k"] == "poll";
        out.push(News {
            thread: *id,
            title,
            who: who.filter(|_| t.is_group),
            text: if poll { String::new() } else { text.trim().chars().take(300).collect() },
            kind: match mime.as_deref() {
                _ if poll => "poll",
                _ if data["parts"][0]["k"] == "touch" => "touch",
                Some(m) if m.starts_with("image/") => "photo",
                Some(m) if m.starts_with("video/") => "video",
                Some(m) if m.starts_with("audio/") => "audio",
                Some(_) => "file",
                None => "other",
            },
        });
    }
    Ok(out)
}
fn file_mime(db: &Connection, guid: &str) -> Result<String> {
    Ok(file(db, guid)?["mime"].as_str().unwrap_or("").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words_without_accents() {
        let find = |text: &str, word: &str| place(&plain(text), &plain(word).iter().map(|c| c.0).collect::<Vec<_>>());
        assert_eq!(find("L’Été à Évian", "ete"), Some("L’".len()));
        assert_eq!(find("L’Été à Évian", "l'ete"), Some(0));
        assert_eq!(find("œuf", "zz"), None);
        let long = format!("{} {}", "é".repeat(200), "trouvé ici");
        let e = excerpt(&long, find(&long, "trouve").unwrap());
        assert!(e.starts_with('…') && e.contains("trouvé ici"), "{e}");
    }
}
