//! Reads a copy of the Messages database and merges it into the archive.
use crate::store;
use anyhow::{Result, bail};
use imessage_database::{
    message_types::{
        app::AppMessage,
        digital_touch::DigitalTouchMessage,
        edited::EditStatus,
        expressives::{BubbleEffect, Expressive, ScreenEffect},
        polls::Poll,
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

/// A message that changes a poll: a vote, a vote taken back, or a new list of choices.
struct Answer {
    guid: String,
    vote: bool,
    /// Nobody: it is mine.
    who: Option<String>,
    date: i64,
    payload: Value,
}
type Answers = HashMap<String, Vec<Answer>>;

/// Everything that answers a poll, by the message it points to.
fn answers(db: &Connection, handles: &HashMap<i32, String>) -> Result<Answers> {
    let mut out = Answers::new();
    let mut stmt = db.prepare(
        "SELECT associated_message_guid, guid, associated_message_type, is_from_me, handle_id, date, payload_data FROM message
         WHERE balloon_bundle_id LIKE '%com.apple.messages.Polls' AND payload_data IS NOT NULL AND associated_message_guid<>guid ORDER BY date, ROWID",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let Ok(payload) = Value::from_reader(std::io::Cursor::new(r.get::<_, Vec<u8>>(6)?)) else {
            continue;
        };
        let who = if r.get(3)? {
            None
        } else {
            let Some(h) = handles.get(&r.get(4)?) else { continue };
            Some(h.clone())
        };
        out.entry(r.get(0)?).or_default().push(Answer {
            guid: r.get(1)?,
            // 4001 is a vote taken back: like 4000, it holds what is left
            vote: matches!(r.get(2)?, 4000 | 4001),
            who,
            date: r.get(5)?,
            payload,
        });
    }
    Ok(out)
}

/// The choices of a poll, each with who voted for it.
fn poll(payload: &Value, guid: &str, answers: &Answers) -> Option<Json> {
    let mut poll = Poll::from_payload(payload).ok()?;
    // once a choice is added, votes point to that change and no longer to the poll
    let (mut all, mut to_read, mut read) = (Vec::new(), vec![guid], HashSet::new());
    while let Some(g) = to_read.pop() {
        if read.insert(g) {
            for a in answers.get(g).into_iter().flatten() {
                all.push(a);
                to_read.push(&a.guid);
            }
        }
    }
    all.sort_by_key(|a| a.date);
    // the last change holds every choice
    if let Some(p) = all.iter().rev().filter(|a| !a.vote).find_map(|a| Poll::from_payload(&a.payload).ok()) {
        poll = p;
    }
    // each vote says everything its author chose: the latest one wins
    let mut ballots: Vec<(&Option<String>, HashSet<String>)> = Vec::new();
    for a in all.iter().filter(|a| a.vote) {
        poll.options.values_mut().for_each(|o| o.votes.clear());
        if poll.count_votes(&a.payload).is_err() {
            continue;
        }
        let chosen = poll.options.iter().filter(|(_, o)| !o.votes.is_empty()).map(|(id, _)| id.clone()).collect();
        ballots.retain(|b| *b.0 != a.who);
        ballots.push((&a.who, chosen));
    }
    let options = poll.order.iter().filter_map(|id| {
        let voted = || ballots.iter().filter(|b| b.1.contains(id));
        Some(json!({
            "t": poll.options.get(id)?.text,
            "me": voted().any(|b| b.0.is_none()),
            "votes": voted().filter_map(|b| b.0.as_ref()).collect::<Vec<_>>(),
        }))
    });
    Some(json!({"k": "poll", "options": options.collect::<Vec<_>>()}))
}

/// A drawing or taps, in thousandths of the canvas from its top left corner. The other kinds are only named.
fn touch(payload: &[u8]) -> Option<Json> {
    let place = |x: u16, y: u16| [u32::from(x) * 1000 / 65535, 1000 - u32::from(y) * 1000 / 65535];
    match DigitalTouchMessage::from_payload(payload).ok()? {
        DigitalTouchMessage::Sketch(s) => {
            let strokes = s.strokes.iter().filter_map(|points| {
                let c = points.first()?.extra;
                Some(json!({"c": [c.r, c.g, c.b], "p": points.iter().map(|p| place(p.x, p.y)).collect::<Vec<_>>()}))
            });
            Some(json!({"k": "touch", "strokes": strokes.collect::<Vec<_>>()}))
        }
        DigitalTouchMessage::Tap(t) => {
            let taps = t
                .taps
                .iter()
                .map(|p| json!({"c": [p.extra.color.r, p.extra.color.g, p.extra.color.b], "at": place(p.x, p.y), "wait": p.extra.delay_ms}));
            Some(json!({"k": "touch", "taps": taps.collect::<Vec<_>>()}))
        }
        _ => None,
    }
}

/// A position that was asked for or shared. The message holds where it was at that moment, never a picture of the map.
fn place(app: &AppMessage) -> Option<Json> {
    use base64::{Engine, prelude::BASE64_STANDARD};
    use std::io::Read;
    let query = app.parse_query_string();
    // the sign at the end is cut by some versions
    let url = app.url?;
    let packed = query
        .get("FindMyMessagePayloadZippedDataKey")
        .copied()
        .or_else(|| url.split("FindMyMessagePayloadZippedDataKey=").nth(1)?.split('&').next())?;
    let packed = packed
        .replace("%2B", "+")
        .replace("%2F", "/")
        .replace("%3D", "=")
        .replace('-', "+")
        .replace('_', "/");
    let packed = packed.trim_end_matches('=');
    let packed = BASE64_STANDARD.decode(format!("{packed}{}", "=".repeat((4 - packed.len() % 4) % 4))).ok()?;
    let read = |from: &mut dyn Read| {
        let mut out = String::new();
        from.take(100_000).read_to_string(&mut out).ok()?;
        serde_json::from_str::<Json>(&out).ok()
    };
    let data = read(&mut flate2::read::DeflateDecoder::new(&packed[..])).or_else(|| read(&mut flate2::read::ZlibDecoder::new(&packed[..])))?;
    let at = &data["initialLocation"];
    let (lat, lon) = (at["latitude"].as_f64(), at["longitude"].as_f64());
    let asked = data["kind"]["request"].is_object();
    if !asked && !data["kind"]["share"].is_object() {
        return None;
    }
    Some(json!({"k": "place", "asked": asked, "lat": lat, "lon": lon, "t": app.ldtext}))
}

/// Cuts a message into bubbles, the way Messages shows it.
fn parts(db: &Connection, m: &Message, files: &[String], answers: &Answers) -> Vec<Json> {
    let text = m.text.as_deref().unwrap_or("");
    if let Variant::App(balloon) = m.variant() {
        if balloon == CustomBalloon::Polls
            && let Some(p) = m.payload_data(db).and_then(|p| poll(&p, &m.guid, answers))
        {
            return vec![p];
        }
        let payload = m.payload_data(db).and_then(|p| parse_ns_keyed_archiver(&p).ok());
        let find_my = balloon == CustomBalloon::FindMy;
        match (balloon, payload) {
            (CustomBalloon::URL, Some(p)) => return vec![link(&p, text, files)],
            (CustomBalloon::URL, None) if !text.is_empty() => return vec![json!({"k": "text", "t": text})],
            (CustomBalloon::Handwriting, _) => return vec![json!({"k": "app", "name": "handwriting"})],
            (CustomBalloon::DigitalTouch, _) if let Some(t) = m.raw_payload_data(db).and_then(|p| touch(&p)) => return vec![t],
            (CustomBalloon::DigitalTouch, _) => return vec![json!({"k": "app", "name": "digital-touch"})],
            (_, Some(p)) => {
                let app = AppMessage::from_map(&p).ok();
                if let Some(p) = app.as_ref().filter(|_| find_my).and_then(place) {
                    return vec![p];
                }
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
        "poll" => {
            let choices = p["options"].as_array()?.iter().filter_map(|o| o["t"].as_str());
            Some(choices.collect::<Vec<_>>().join("\n"))
        }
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
    // an old Mac knows nothing of polls
    let answers = answers(&src, &handles).unwrap_or_default();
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
            None => parts(&src, &m, of_message.get(&m.rowid).unwrap_or(&none), &answers),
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
        assert_eq!((r.messages, r.added, r.deleted), (15, 15, 0));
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
    fn polls() {
        let (path, mut db) = (invented("polls"), store::open(Path::new(":memory:")).unwrap());
        run(&path, &mut db, "mac", 1).unwrap();
        let book = Book::load(&db).unwrap();
        let thread = *book.threads.iter().find(|(_, t)| t.is_group).unwrap().0;
        let page = view::messages(&db, &book, thread, &Page::default()).unwrap().unwrap();
        let polls: Vec<&Json> = page["messages"].as_array().unwrap().iter().filter(|m| m["parts"][0]["k"] == "poll").collect();
        assert_eq!(polls.len(), 1);
        // a choice was added later, one person changed their mind, another took their vote back, and one vote points to the change
        let o = polls[0]["parts"][0]["options"].as_array().unwrap();
        let seen: Vec<_> = o
            .iter()
            .map(|o| (o["t"].as_str().unwrap(), o["me"] == true, o["votes"].as_array().unwrap().len()))
            .collect();
        assert_eq!(seen, [("Vendredi", true, 0), ("Samedi", true, 1), ("Dimanche", false, 0)]);
        assert!(o[1]["votes"][0]["name"].is_string());
        // a drawing, and a position asked for then shared
        let parts: Vec<&Json> = page["messages"].as_array().unwrap().iter().map(|m| &m["parts"][0]).collect();
        let drawing = parts.iter().find(|p| p["k"] == "touch").unwrap();
        assert_eq!(drawing["strokes"][0], json!({"c": [255, 45, 85], "p": [[0, 1000], [500, 500], [1000, 0]]}));
        let places: Vec<_> = parts.iter().filter(|p| p["k"] == "place").collect();
        assert_eq!((places.len(), &places[0]["asked"], &places[1]["asked"]), (2, &json!(true), &json!(false)));
        assert_eq!((&places[1]["lat"], &places[1]["lon"]), (&json!(48.8584), &json!(2.2945)));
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
