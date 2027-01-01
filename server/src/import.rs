//! Reads a copy of the Messages database and merges it into the archive.
use crate::store;
use anyhow::{Result, bail};
use imessage_database::{
    message_types::{
        app::AppMessage,
        edited::EditStatus,
        expressives::{BubbleEffect, Expressive, ScreenEffect},
        url::URLMessage,
        variants::{BalloonProvider, CustomBalloon, Tapback, TapbackAction, URLOverride, Variant},
    },
    plist::Value,
    rusqlite::{Connection, OptionalExtension, params},
    tables::{
        capabilities::Capabilities,
        messages::{
            Message,
            models::{BubbleComponent, GroupAction},
        },
        table::get_connection,
    },
    util::{plist::parse_ns_keyed_archiver, query_context::QueryContext},
};
use serde::Serialize;
use serde_json::{Value as Json, json};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub messages: usize,
    pub added: usize,
    pub deleted: usize,
    /// Set when far too many messages vanished at once: nothing is marked as deleted then.
    pub suspicious: bool,
    /// Received just now and not read yet: worth a notification.
    #[serde(skip)]
    pub fresh: Vec<String>,
}

/// Apple counts in nanoseconds since 2001; old rows count in seconds.
fn millis(stamp: i64) -> i64 {
    if stamp == 0 {
        0
    } else if stamp.abs() > 1_000_000_000_000 {
        stamp / 1_000_000 + 978_307_200_000
    } else {
        stamp * 1000 + 978_307_200_000
    }
}

fn effect(m: &Message) -> Option<&'static str> {
    Some(match m.get_expressive() {
        Expressive::Bubble(BubbleEffect::Slam) => "slam",
        Expressive::Bubble(BubbleEffect::Loud) => "loud",
        Expressive::Bubble(BubbleEffect::Gentle) => "gentle",
        Expressive::Bubble(BubbleEffect::InvisibleInk) => "ink",
        Expressive::Screen(ScreenEffect::Confetti) => "confetti",
        Expressive::Screen(ScreenEffect::Echo) => "echo",
        Expressive::Screen(ScreenEffect::Fireworks) => "fireworks",
        Expressive::Screen(ScreenEffect::Balloons) => "balloons",
        Expressive::Screen(ScreenEffect::Heart) => "heart",
        Expressive::Screen(ScreenEffect::Lasers) => "lasers",
        Expressive::Screen(ScreenEffect::Spotlight) => "spotlight",
        Expressive::Screen(ScreenEffect::Sparkles) => "celebration",
        _ => return None,
    })
}

fn link(payload: &Value, text: &str, files: &[String]) -> Json {
    let (mut title, mut url, mut site) = (None, None, None);
    if let Ok(parsed) = URLMessage::get_url_message_override(payload) {
        match &parsed {
            URLOverride::Normal(u) => {
                title = u.title.map(String::from);
                site = u.site_name.map(String::from);
                url = u.get_url().map(String::from);
            }
            URLOverride::AppleMusic(x) => {
                title = x.track_name.map(String::from);
                url = x.url.map(String::from);
            }
            URLOverride::AppStore(x) => {
                title = x.app_name.map(String::from);
                url = x.url.map(String::from);
            }
            URLOverride::Collaboration(x) => {
                title = x.title.map(String::from);
                url = x.url.map(String::from);
            }
            URLOverride::SharedPlacemark(x) => {
                title = x.place_name.map(String::from);
                url = x.url.map(String::from);
            }
        }
    }
    let url = url.unwrap_or_else(|| text.trim().to_string());
    json!({"k": "link", "url": url, "title": title, "site": site, "files": files})
}

/// Cuts a message into bubbles, the way Messages shows it.
fn parts(db: &Connection, m: &Message, files: &[String]) -> Vec<Json> {
    let text = m.text.as_deref().unwrap_or("");
    if let Variant::App(balloon) = m.variant() {
        let payload = m.payload_data(db).and_then(|p| parse_ns_keyed_archiver(&p).ok());
        match (balloon, payload) {
            (CustomBalloon::URL, Some(p)) => return vec![link(&p, text, files)],
            (CustomBalloon::URL, None) if !text.is_empty() => return vec![json!({"k": "text", "t": text})],
            (CustomBalloon::Handwriting, _) => return vec![json!({"k": "app", "name": "handwriting"})],
            (CustomBalloon::DigitalTouch, _) => return vec![json!({"k": "app", "name": "digital-touch"})],
            (_, Some(p)) => {
                let app = AppMessage::from_map(&p).ok();
                let first = |a: &AppMessage| a.ldtext.or(a.caption).or(a.title).or(a.subcaption).map(String::from);
                return vec![json!({
                    "k": "app",
                    "name": app.as_ref().and_then(|a| a.app_name),
                    "t": app.as_ref().and_then(first),
                    "sub": app.as_ref().and_then(|a| a.subcaption),
                    "files": files,
                })];
            }
            _ if files.is_empty() && text.is_empty() => return vec![json!({"k": "app"})],
            _ => {}
        }
    }
    let mut out: Vec<Json> = Vec::new();
    for (i, component) in m.components.iter().enumerate() {
        match component {
            BubbleComponent::Run(ranges) => {
                let mut run = String::new();
                for range in ranges {
                    if let Some(meta) = &range.attachment {
                        let Some(guid) = &meta.guid else { continue };
                        if !run.trim().is_empty() {
                            out.push(json!({"k": "text", "t": run.trim(), "i": i}));
                        }
                        run.clear();
                        out.push(json!({"k": "file", "id": guid, "i": i, "said": meta.transcription}));
                    } else if let Some(piece) = text.get(range.start..range.end) {
                        run.push_str(piece);
                    }
                }
                let run = run.replace(['\u{FFFC}', '\u{FFFD}'], "");
                if !run.trim().is_empty() {
                    let mut part = json!({"k": "text", "t": run.trim(), "i": i});
                    if let Some(p) = m.edited_parts.as_ref().and_then(|e| e.parts.get(i))
                        && p.status == EditStatus::Edited
                        && p.edit_history.len() > 1
                    {
                        let before = &p.edit_history[..p.edit_history.len() - 1];
                        part["before"] = before.iter().map(|e| e.text.trim()).collect();
                    }
                    out.push(part);
                }
            }
            BubbleComponent::App => {}
            BubbleComponent::Retracted => out.push(json!({"k": "unsent", "i": i})),
        }
    }
    // rows without a readable body still have their text and files
    if out.is_empty() {
        out.extend(files.iter().enumerate().map(|(i, id)| json!({"k": "file", "id": id, "i": i})));
        let text = text.replace('\u{FFFC}', "");
        if !text.trim().is_empty() {
            out.push(json!({"k": "text", "t": text.trim(), "i": files.len()}));
        }
    }
    out
}

/// A grey line in the middle: who joined, left, renamed the group…
fn note(m: &Message, handles: &HashMap<i32, String>) -> Option<Json> {
    let person = |id: i32| handles.get(&id).cloned();
    Some(match m.group_action()? {
        GroupAction::ParticipantAdded(id) => json!({"k": "note", "what": "added", "who": person(id)}),
        GroupAction::ParticipantRemoved(id) => json!({"k": "note", "what": "removed", "who": person(id)}),
        GroupAction::NameChange(name) => json!({"k": "note", "what": "named", "t": name}),
        GroupAction::ParticipantLeft => json!({"k": "note", "what": "left"}),
        GroupAction::GroupIconChanged => json!({"k": "note", "what": "photo"}),
        GroupAction::GroupIconRemoved => json!({"k": "note", "what": "no-photo"}),
        GroupAction::ChatBackgroundChanged => json!({"k": "note", "what": "background"}),
        GroupAction::ChatBackgroundRemoved => json!({"k": "note", "what": "no-background"}),
        GroupAction::PhoneNumberChanged(_) => return None,
    })
}

fn readable(parts: &[Json]) -> String {
    let words = parts.iter().filter_map(|p| match p["k"].as_str()? {
        "link" => Some(format!("{} {}", p["title"].as_str().unwrap_or(""), p["url"].as_str().unwrap_or(""))),
        _ => p["t"].as_str().map(String::from),
    });
    words.collect::<Vec<_>>().join("\n")
}

pub fn run(snapshot: &Path, archive: &mut Connection, device: &str, now: i64) -> Result<Report> {
    let src = get_connection(snapshot).map_err(|e| anyhow::anyhow!("{e}"))?;
    let caps = Capabilities::determine(&src).map_err(|e| anyhow::anyhow!("{e}"))?;
    let tx = archive.transaction()?;
    let mut report = Report::default();

    let handles: HashMap<i32, String> = src
        .prepare("SELECT ROWID, id FROM handle")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<Result<_, _>>()?;

    // conversations
    let mut members: HashMap<i32, Vec<String>> = HashMap::new();
    for row in src
        .prepare("SELECT chat_id, handle_id FROM chat_handle_join ORDER BY rowid")?
        .query_map([], |r| Ok((r.get::<_, i32>(0)?, r.get::<_, i32>(1)?)))?
    {
        let (chat, handle) = row?;
        if let Some(h) = handles.get(&handle) {
            members.entry(chat).or_default().push(h.clone());
        }
    }
    let mut chats: HashMap<i32, i64> = HashMap::new();
    let mut stmt = src.prepare("SELECT ROWID, guid, chat_identifier, style, service_name, display_name, properties FROM chat")?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let (rowid, guid): (i32, String) = (r.get(0)?, r.get(1)?);
        let photo = r.get::<_, Option<Vec<u8>>>(6)?.and_then(|b| {
            let v = Value::from_reader(std::io::Cursor::new(b)).ok()?;
            Some(v.as_dictionary()?.get("groupPhotoGuid")?.as_string()?.to_string())
        });
        tx.execute(
            "INSERT INTO chats(guid,ident,is_group,service,name,members,photo) VALUES(?1,?2,?3,?4,?5,?6,?7)
             ON CONFLICT(guid) DO UPDATE SET ident=?2,is_group=?3,service=?4,name=?5,members=?6,photo=?7",
            params![
                guid,
                r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                r.get::<_, Option<i64>>(3)? == Some(43),
                r.get::<_, Option<String>>(4)?,
                r.get::<_, Option<String>>(5)?.filter(|n| !n.is_empty()),
                serde_json::to_string(members.get(&rowid).unwrap_or(&Vec::new()))?,
                photo
            ],
        )?;
        chats.insert(rowid, tx.query_row("SELECT id FROM chats WHERE guid=?1", [guid], |r| r.get(0))?);
    }
    if chats.is_empty() {
        bail!("no conversation in this database");
    }

    // files: only what is needed to ask the Mac for them
    let mut of_message: HashMap<i32, Vec<String>> = HashMap::new();
    let mut stmt = src.prepare(
        "SELECT j.message_id, a.guid, a.transfer_name, a.mime_type, a.uti, a.total_bytes, a.filename, a.is_sticker
         FROM attachment a LEFT JOIN message_attachment_join j ON j.attachment_id=a.ROWID ORDER BY a.ROWID",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let guid: String = r.get(1)?;
        let mime: Option<String> = r.get(3)?;
        let uti: Option<String> = r.get(4)?;
        let mime = mime.or_else(|| match uti.as_deref() {
            Some("com.apple.coreaudio-format") => Some("audio/x-caf".into()),
            _ => None,
        });
        tx.execute(
            "INSERT INTO files(guid,name,mime,size,path,sticker) VALUES(?1,?2,?3,?4,?5,?6)
             ON CONFLICT(guid) DO UPDATE SET name=?2,mime=?3,size=?4,path=coalesce(?5,path),sticker=?6",
            params![
                guid,
                r.get::<_, Option<String>>(2)?,
                mime,
                r.get::<_, Option<i64>>(5)?.unwrap_or(0),
                r.get::<_, Option<String>>(6)?,
                r.get::<_, Option<bool>>(7)?.unwrap_or(false)
            ],
        )?;
        if let Some(m) = r.get::<_, Option<i32>>(0)? {
            of_message.entry(m).or_default().push(guid);
        }
    }

    // messages
    let none = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut reactions: Vec<(String, usize, bool, String, Option<String>)> = Vec::new();
    let everything = QueryContext::default();
    let mut stmt = Message::stream_rows(&src, &caps, &everything).map_err(|e| anyhow::anyhow!("{e}"))?;
    for m in Message::rows(&mut stmt, []).map_err(|e| anyhow::anyhow!("{e}"))? {
        let Ok(m) = m else { continue };
        let sender = m.handle_id.and_then(|h| handles.get(&h)).cloned();
        match m.variant() {
            Variant::Tapback(_, action, tapback) => {
                let Some((part, target)) = m.clean_associated_guid() else { continue };
                let kind = match tapback {
                    Tapback::Loved => "love",
                    Tapback::Liked => "like",
                    Tapback::Disliked => "dislike",
                    Tapback::Laughed => "laugh",
                    Tapback::Emphasized => "emphasize",
                    Tapback::Questioned => "question",
                    Tapback::Emoji(Some(e)) => e,
                    _ => continue,
                };
                let kind = (action == TapbackAction::Added).then(|| kind.to_string());
                reactions.push((target.to_string(), part, m.is_from_me, sender.unwrap_or_default(), kind));
                continue;
            }
            Variant::Vote | Variant::PollUpdate | Variant::Unknown(_) | Variant::SharePlay => continue,
            _ => {}
        }
        let Some(chat) = m.chat_rowid().and_then(|c| chats.get(&c)) else { continue };
        let parts = match note(&m, &handles) {
            Some(n) => vec![n],
            None if m.item_type != 0 => continue,
            None => parts(&src, &m, of_message.get(&m.rowid).unwrap_or(&none)),
        };
        report.messages += 1;
        let guid = m.guid.clone();
        let old: Option<(String, Option<i64>)> = tx
            .prepare_cached("SELECT data, deleted FROM messages WHERE guid=?1")?
            .query_row([&guid], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        seen.insert(guid.clone());

        // unsent after we got it: keep what it said
        let unsent = !parts.is_empty() && parts.iter().all(|p| p["k"] == "unsent");
        let had_content = old.as_ref().is_some_and(|(d, _)| !d.contains("\"k\":\"unsent\""));
        let gone = m.is_deleted() || (unsent && had_content);
        if unsent && had_content {
            tx.execute("UPDATE messages SET deleted=coalesce(deleted,?2) WHERE guid=?1", params![guid, now])?;
            continue;
        }
        let data = json!({
            "parts": parts,
            "effect": effect(&m),
            "reply": m.thread_originator_guid,
            "reply_part": m.thread_originator_part.as_deref().and_then(|p| p.split(':').next()?.parse::<i64>().ok()),
        })
        .to_string();
        report.added += usize::from(old.is_none());
        let unread = !m.is_from_me && !m.is_read && m.item_type == 0;
        if old.is_none() && unread && !gone && now * 1000 - millis(m.date) < 15 * 60_000 {
            report.fresh.push(guid.clone());
        }
        let deleted = if gone { old.as_ref().and_then(|o| o.1).or(Some(now)) } else { None };
        tx.prepare_cached(
            "INSERT INTO messages VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
             ON CONFLICT(guid) DO UPDATE SET chat=?2,date=?3,me=?4,sender=?5,service=?6,read_at=?7,unread=?8,text=?9,data=?10,deleted=?11",
        )?
        .execute(params![
            guid,
            chat,
            millis(m.date),
            m.is_from_me,
            sender,
            m.service,
            (m.is_from_me && m.date_read != 0).then(|| millis(m.date_read)),
            unread,
            readable(&parts),
            data,
            deleted
        ])?;
    }

    // what this Mac had and no longer has was deleted there, unless another Mac still holds it
    let before: i64 = tx.query_row("SELECT count(*) FROM present WHERE device=?1", [device], |r| r.get(0))?;
    tx.execute_batch("CREATE TEMP TABLE IF NOT EXISTS here(guid TEXT PRIMARY KEY); DELETE FROM here;")?;
    for guid in &seen {
        tx.prepare_cached("INSERT INTO here VALUES(?1)")?.execute([guid])?;
    }
    let missing: Vec<String> = tx
        .prepare("SELECT guid FROM present WHERE device=?1 AND guid NOT IN (SELECT guid FROM here)")?
        .query_map([device], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    tx.execute("DELETE FROM present WHERE device=?1", [device])?;
    tx.execute("INSERT INTO present SELECT ?1, guid FROM here", [device])?;
    if missing.len() > 200 && missing.len() as i64 * 4 > before {
        report.suspicious = true;
    } else {
        for guid in &missing {
            report.deleted += tx
                .prepare_cached(
                    "UPDATE messages SET deleted=?2 WHERE guid=?1 AND deleted IS NULL AND NOT EXISTS (SELECT 1 FROM present WHERE present.guid=?1)",
                )?
                .execute(params![guid, now])?;
        }
    }

    // reactions: the latest one of each person wins
    tx.execute("DELETE FROM reactions WHERE target IN (SELECT guid FROM here)", [])?;
    for (target, part, me, who, kind) in &reactions {
        match kind {
            Some(k) => tx
                .prepare_cached("INSERT OR REPLACE INTO reactions VALUES(?1,?2,?3,?4,?5)")?
                .execute(params![target, *part as i64, me, who, k])?,
            None => tx
                .prepare_cached("DELETE FROM reactions WHERE target=?1 AND part=?2 AND me=?3 AND sender=?4")?
                .execute(params![target, *part as i64, me, who])?,
        };
    }
    store::set(&tx, "imported", &now.to_string())?;
    store::bump(&tx)?;
    tx.commit()?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view::{self, Book, Page};

    fn invented(name: &str) -> std::path::PathBuf {
        let path = std::env::temp_dir().join(format!("imwassage-{name}-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        Connection::open(&path).unwrap().execute_batch(include_str!("../tests/invented.sql")).unwrap();
        path
    }

    #[test]
    fn whole_import() {
        let (path, mut db) = (invented("whole"), store::open(Path::new(":memory:")).unwrap());
        let r = run(&path, &mut db, "mac", 1).unwrap();
        assert_eq!((r.messages, r.added, r.deleted), (11, 11, 0));
        assert_eq!(run(&path, &mut db, "mac", 2).unwrap().added, 0);

        // one person, two addresses: a single conversation
        db.execute("INSERT INTO contacts(id,name,phones,emails,birthday,photo) VALUES('c','Camille Roux','[\"06 39 98 04 12\"]','[\"Camille@example.com\"]',NULL,NULL)", []).unwrap();
        let book = Book::load(&db).unwrap();
        let list = view::conversations(&db, &book).unwrap();
        assert_eq!(list.as_array().unwrap().len(), 3);
        assert_eq!((&list[0]["sms"], &list[0]["unread"]), (&json!(true), &json!(1)));
        assert_eq!(list[1]["name"], "Camille Roux");
        let page = view::messages(&db, &book, list[1]["id"].as_i64().unwrap(), &Page::default()).unwrap().unwrap();
        let m = page["messages"].as_array().unwrap();
        assert_eq!(m.len(), 7);
        assert_eq!(m[1]["reactions"][0]["kind"], "love");
        assert!(m[1]["read"].is_i64());
        assert_eq!(m[3]["parts"][0]["file"]["name"], "ciel.heic");
        assert_eq!(m[4]["parts"][0]["file"]["mime"], "audio/x-caf");
        assert_eq!((&m[5]["reply"]["text"], &m[6]["effect"]), (&json!("Vers 19 h"), &json!("confetti")));
        assert_eq!(list[2]["name"], "Raclette 🧀");
        let media = view::messages(
            &db,
            &book,
            list[1]["id"].as_i64().unwrap(),
            &Page {
                media: true,
                ..Page::default()
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(media["messages"].as_array().unwrap().len(), 2);
        let ask = |q: view::Query| view::search(&db, &book, &q).unwrap()["hits"].as_array().unwrap().len();
        let words = |q: &str| view::Query {
            q: q.into(),
            ..Default::default()
        };
        assert!(ask(words("19 h")) >= 2 && ask(words("h 19")) == ask(words("19 h")));
        assert_eq!(ask(words("%")), 0);
        let all = ask(words(""));
        let who = |w: &str| view::Query {
            who: w.into(),
            ..Default::default()
        };
        // one person, whatever the address
        assert_eq!(ask(who("camille@example.com")), ask(who("+33639980412")));
        assert!(ask(who("me")) > 0 && ask(who("me")) + ask(who("camille@example.com")) < all);
        let people = view::people(&db, &book).unwrap();
        assert!(people.as_array().unwrap().iter().any(|p| p["name"] == "Camille Roux"));
        // around the third message: nothing is lost, and the end is reached
        let id = list[1]["id"].as_i64().unwrap();
        let at = m[2]["date"].as_i64();
        let around = |limit| {
            let page = Page {
                around: at,
                limit: Some(limit),
                ..Page::default()
            };
            view::messages(&db, &book, id, &page).unwrap().unwrap()
        };
        assert_eq!((around(80)["messages"].as_array().unwrap().len(), &around(80)["later"]), (7, &json!(false)));
        assert_eq!((around(2)["messages"].as_array().unwrap().len(), &around(2)["later"]), (4, &json!(true)));
        let news = view::news(&db, &book, &["M-8".into()]).unwrap();
        assert_eq!(news.len(), 1);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn deleted_messages_stay() {
        let (path, mut db) = (invented("deleted"), store::open(Path::new(":memory:")).unwrap());
        run(&path, &mut db, "mac", 1).unwrap();
        Connection::open(&path)
            .unwrap()
            .execute_batch("DELETE FROM message WHERE guid='M-8'; DELETE FROM chat_message_join WHERE message_id=8;")
            .unwrap();
        assert_eq!(run(&path, &mut db, "mac", 7).unwrap().deleted, 1);
        assert_eq!(run(&path, &mut db, "mac", 9).unwrap().deleted, 0);
        let (text, when): (String, i64) = db
            .query_row("SELECT text, deleted FROM messages WHERE guid='M-8'", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!((text.as_str(), when), ("Parfait", 7));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn two_macs() {
        let (one, two, mut db) = (invented("one"), invented("two"), store::open(Path::new(":memory:")).unwrap());
        let gone = "DELETE FROM message WHERE guid='M-8'; DELETE FROM chat_message_join WHERE message_id=8;";
        run(&one, &mut db, "one", 1).unwrap();
        run(&two, &mut db, "two", 2).unwrap();
        // the second Mac knows nothing of a message: it was never there
        Connection::open(&two).unwrap().execute_batch(gone).unwrap();
        assert_eq!(run(&two, &mut db, "two", 3).unwrap().deleted, 0);
        assert_eq!(run(&one, &mut db, "one", 4).unwrap().deleted, 0);
        // gone everywhere
        Connection::open(&one).unwrap().execute_batch(gone).unwrap();
        assert_eq!(run(&one, &mut db, "one", 5).unwrap().deleted, 1);
        std::fs::remove_file(one).unwrap();
        std::fs::remove_file(two).unwrap();
    }
}
