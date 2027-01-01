mod auth;
mod import;
mod store;
mod sync;
mod view;

use anyhow::Context;
use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path as Param, Query, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post, put},
};
use futures_util::StreamExt;
use imessage_database::rusqlite::{Connection, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::io::AsyncWriteExt;
use tower::ServiceExt;

struct App {
    dir: PathBuf,
    db: Mutex<Connection>,
    /// Pairing code: value, end of validity, tries left.
    pairing: Mutex<Option<(String, i64, u8)>>,
    /// Failed sign-ins: count, and when the last one happened.
    failures: Mutex<(u32, i64)>,
    importing: tokio::sync::Mutex<()>,
}
type Shared = State<Arc<App>>;

struct Fail(StatusCode, String);
impl<E: Into<anyhow::Error>> From<E> for Fail {
    fn from(e: E) -> Self {
        eprintln!("error: {:#}", e.into());
        Self(StatusCode::INTERNAL_SERVER_ERROR, "internal".into())
    }
}
impl IntoResponse for Fail {
    fn into_response(self) -> Response {
        (self.0, Json(json!({"error": self.1}))).into_response()
    }
}
type Reply<T = Json<Value>> = Result<T, Fail>;
fn no<T>(code: StatusCode, why: &str) -> Reply<T> {
    Err(Fail(code, why.into()))
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

impl App {
    /// Runs database work away from the async threads.
    async fn with<T: Send + 'static>(
        self: &Arc<Self>,
        f: impl FnOnce(&mut Connection) -> anyhow::Result<T> + Send + 'static,
    ) -> Result<T, Fail> {
        let app = self.clone();
        Ok(tokio::task::spawn_blocking(move || f(&mut app.db.lock().unwrap_or_else(|e| e.into_inner()))).await??)
    }
    fn blocked(&self) -> bool {
        let f = self.failures.lock().unwrap();
        f.0 >= 8 && now() - f.1 < 60
    }
    fn failed(&self, wrong: bool) {
        let mut f = self.failures.lock().unwrap();
        *f = if wrong { (if now() - f.1 > 600 { 1 } else { f.0 + 1 }, now()) } else { (0, 0) };
    }
    fn file(&self, guid: &str, kind: &str) -> PathBuf {
        let end = guid.get(guid.len().saturating_sub(2)..).unwrap_or("x").to_lowercase();
        self.dir.join("files").join(end).join(format!("{guid}.{kind}"))
    }
}

fn cookie(headers: &HeaderMap) -> Option<&str> {
    headers.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';')).find_map(|c| c.trim().strip_prefix("imwassage="))
}

// --- doors: one for browsers, one for Macs

async fn browser(State(app): Shared, req: Request, next: Next) -> Reply<Response> {
    let Some(token) = cookie(req.headers()).map(String::from) else { return no(StatusCode::UNAUTHORIZED, "sign-in") };
    if !app.with(move |db| Ok(auth::valid(db, "sessions", &token, now()))).await? {
        return no(StatusCode::UNAUTHORIZED, "sign-in");
    }
    Ok(next.run(req).await)
}

async fn mac(State(app): Shared, req: Request, next: Next) -> Reply<Response> {
    let token = req.headers().get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()?.strip_prefix("Bearer ").map(String::from));
    let Some(token) = token else { return no(StatusCode::UNAUTHORIZED, "pair") };
    if !app.with(move |db| Ok(auth::valid(db, "devices", &token, now()))).await? {
        return no(StatusCode::UNAUTHORIZED, "pair");
    }
    Ok(next.run(req).await)
}

/// A page from another site must not be able to act here, and the page itself loads nothing from elsewhere.
async fn armour(req: Request, next: Next) -> Response {
    let other = req.headers().get("sec-fetch-site").is_some_and(|v| v != "same-origin" && v != "none");
    if other && req.uri().path().starts_with("/api/") {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    for (k, v) in [
        ("content-security-policy", "default-src 'self'; img-src 'self' blob: data:; media-src 'self' blob:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'; object-src 'none'"),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        ("x-robots-tag", "noindex"),
    ] {
        h.insert(k, HeaderValue::from_static(v));
    }
    h.entry("cache-control").or_insert(HeaderValue::from_static("no-store"));
    res
}

// --- signing in

fn signed_in(token: &str, headers: &HeaderMap) -> Response {
    let secure = headers.get("x-forwarded-proto").is_some_and(|v| v == "https");
    let c = format!("imwassage={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}{}", auth::SESSION_SECONDS, if secure { "; Secure" } else { "" });
    ([(header::SET_COOKIE, c)], Json(json!({"ok": true}))).into_response()
}

async fn hello(State(app): Shared, headers: HeaderMap) -> Reply {
    let token = cookie(&headers).map(String::from);
    let (ready, signed) = app
        .with(move |db| Ok((store::get(db, "password")?.is_some(), token.is_some_and(|t| auth::valid(db, "sessions", &t, now())))))
        .await?;
    Ok(Json(json!({"app": "imwassage", "version": env!("CARGO_PKG_VERSION"), "ready": ready, "signed": signed})))
}

#[derive(Deserialize)]
struct Login {
    password: String,
    code: Option<String>,
}

/// First visit: the code printed by the server proves that you own it.
async fn setup(State(app): Shared, headers: HeaderMap, Json(l): Json<Login>) -> Reply<Response> {
    if app.blocked() {
        return no(StatusCode::TOO_MANY_REQUESTS, "wait");
    }
    if l.password.chars().count() < 8 {
        return no(StatusCode::BAD_REQUEST, "short");
    }
    let code = auth::clean_code(l.code.as_deref().unwrap_or(""));
    let done = app
        .with(move |db| {
            let expected = store::get(db, "setup")?.unwrap_or_default();
            if store::get(db, "password")?.is_some() || expected.is_empty() || !auth::same(&expected, &code) {
                return Ok(None);
            }
            auth::set_password(db, &l.password)?;
            db.execute("DELETE FROM meta WHERE key='setup'", [])?;
            Ok(Some(auth::open_session(db, now())?))
        })
        .await?;
    app.failed(done.is_none());
    match done {
        Some(t) => Ok(signed_in(&t, &headers)),
        None => no(StatusCode::FORBIDDEN, "code"),
    }
}

async fn login(State(app): Shared, headers: HeaderMap, Json(l): Json<Login>) -> Reply<Response> {
    if app.blocked() {
        return no(StatusCode::TOO_MANY_REQUESTS, "wait");
    }
    let hash = app.with(|db| store::get(db, "password")).await?.unwrap_or_default();
    let good = tokio::task::spawn_blocking(move || auth::check_password(&hash, &l.password)).await?;
    app.failed(!good);
    if !good {
        return no(StatusCode::FORBIDDEN, "password");
    }
    let token = app.with(|db| auth::open_session(db, now())).await?;
    Ok(signed_in(&token, &headers))
}

async fn logout(State(app): Shared, headers: HeaderMap) -> Reply {
    if let Some(t) = cookie(&headers).map(auth::digest) {
        app.with(move |db| Ok(db.execute("DELETE FROM sessions WHERE hash=?1", [t])?)).await?;
    }
    Ok(Json(json!({"ok": true})))
}

// --- reading

async fn status(State(app): Shared) -> Reply {
    Ok(Json(
        app.with(|db| {
            let n = |k: &str| anyhow::Ok(store::get(db, k)?.and_then(|v| v.parse::<i64>().ok()));
            let devices: Vec<Value> = db
                .prepare("SELECT hash,name,created,seen FROM devices ORDER BY created")?
                .query_map([], |r| {
                    let hash: String = r.get(0)?;
                    Ok(json!({"id": &hash[..16], "name": r.get::<_, String>(1)?, "created": r.get::<_, i64>(2)?, "seen": r.get::<_, i64>(3)?}))
                })?
                .collect::<Result<_, _>>()?;
            Ok(json!({"change": n("version")?.unwrap_or(0), "imported": n("imported")?, "devices": devices,
                "photos": store::get(db, "photos")?.as_deref() != Some("0"), "videos": store::get(db, "videos")?.as_deref() != Some("0")}))
        })
        .await?,
    ))
}

async fn options(State(app): Shared, Json(o): Json<std::collections::HashMap<String, bool>>) -> Reply {
    app.with(move |db| {
        for (k, v) in o.iter().filter(|(k, _)| ["photos", "videos"].contains(&k.as_str())) {
            store::set(db, k, if *v { "1" } else { "0" })?;
        }
        Ok(())
    })
    .await?;
    Ok(Json(json!({"ok": true})))
}

async fn conversations(State(app): Shared) -> Reply {
    Ok(Json(app.with(|db| view::conversations(db, &view::Book::load(db)?)).await?))
}

async fn messages(State(app): Shared, Param(id): Param<i64>, Query(p): Query<view::Page>) -> Reply {
    let found = app.with(move |db| view::messages(db, &view::Book::load(db)?, id, &p)).await?;
    found.map(Json).map_or_else(|| no(StatusCode::NOT_FOUND, "conversation"), Ok)
}

#[derive(Deserialize)]
struct Words {
    q: String,
}
async fn search(State(app): Shared, Query(w): Query<Words>) -> Reply {
    if w.q.trim().is_empty() {
        return Ok(Json(json!({})));
    }
    Ok(Json(app.with(move |db| view::search(db, &view::Book::load(db)?, w.q.trim())).await?))
}

#[derive(Deserialize)]
struct Look {
    background: Option<String>,
}
async fn look(State(app): Shared, Param(id): Param<i64>, Json(l): Json<Look>) -> Reply {
    let b = l.background.filter(|b| ["aurore", "ciel", "eau", "couleur", "photo"].contains(&b.as_str()));
    app.with(move |db| {
        match b {
            Some(b) => db.execute("INSERT OR REPLACE INTO looks VALUES(?1,?2)", params![id, b])?,
            None => db.execute("DELETE FROM looks WHERE chat=?1", [id])?,
        };
        Ok(())
    })
    .await?;
    Ok(Json(json!({"ok": true})))
}

/// A picture of your own behind a conversation.
async fn look_photo(State(app): Shared, Param(id): Param<i64>, body: axum::body::Bytes) -> Reply {
    let mime = match body.get(..12) {
        Some([0xFF, 0xD8, ..]) => "image/jpeg",
        Some([0x89, b'P', b'N', b'G', ..]) => "image/png",
        Some([b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P']) => "image/webp",
        _ => return no(StatusCode::BAD_REQUEST, "image"),
    };
    let guid = format!("look-{id}");
    let path = app.file(&guid, "original");
    tokio::fs::create_dir_all(path.parent().context("folder")?).await?;
    tokio::fs::write(path, &body).await?;
    app.with(move |db| {
        db.execute("INSERT OR REPLACE INTO files(guid,mime,size,sticker,have) VALUES(?1,?2,?3,0,1)", params![guid, mime, body.len() as i64])?;
        Ok(db.execute("INSERT OR REPLACE INTO looks VALUES(?1,'photo')", [id])?)
    })
    .await?;
    Ok(Json(json!({"ok": true})))
}

async fn portrait(State(app): Shared, Param(id): Param<String>) -> Reply<Response> {
    let photo: Option<Vec<u8>> = app.with(move |db| Ok(db.query_row("SELECT photo FROM contacts WHERE id=?1", [id], |r| r.get(0)).unwrap_or(None))).await?;
    match photo {
        Some(p) => Ok(([(header::CONTENT_TYPE, "image/jpeg"), (header::CACHE_CONTROL, "private, max-age=3600")], p).into_response()),
        None => no(StatusCode::NOT_FOUND, "photo"),
    }
}

/// Only these types are shown in the page. Anything else is a download: a file someone sent must never run here.
fn shown(mime: &str) -> bool {
    matches!(
        mime,
        "image/jpeg" | "image/png" | "image/gif" | "image/webp" | "image/heic" | "image/heif" | "image/avif" | "image/tiff"
            | "video/quicktime" | "video/mp4" | "video/3gpp" | "video/x-m4v"
            | "audio/mp4" | "audio/x-m4a" | "audio/mpeg" | "audio/x-caf" | "audio/amr" | "audio/x-wav" | "audio/wav"
    )
}

async fn file(State(app): Shared, Param((guid, kind)): Param<(String, String)>, req: Request) -> Reply<Response> {
    if !sync::is_guid(&guid) || !["original", "preview"].contains(&kind.as_str()) {
        return no(StatusCode::NOT_FOUND, "file");
    }
    let id = guid.clone();
    let row: Option<(Option<String>, Option<String>, Option<String>)> = app
        .with(move |db| Ok(db.query_row("SELECT name,mime,preview FROM files WHERE guid=?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).ok()))
        .await?;
    let Some((name, mime, preview)) = row else { return no(StatusCode::NOT_FOUND, "file") };
    let mime = if kind == "preview" { preview } else { mime }.unwrap_or_else(|| "application/octet-stream".into());
    let path = app.file(&guid, &kind);
    if !path.exists() {
        return no(StatusCode::NOT_FOUND, "file");
    }
    let mut res = tower_http::services::ServeFile::new(path).oneshot(req).await?.map(Body::new);
    let safe = shown(&mime);
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_str(if safe { &mime } else { "application/octet-stream" })?);
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=86400"));
    let name: String = name.unwrap_or_default().bytes().map(|b| if b.is_ascii_alphanumeric() || b".-_".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    h.insert(header::CONTENT_DISPOSITION, HeaderValue::from_str(&format!("{}; filename*=UTF-8''{name}", if safe { "inline" } else { "attachment" }))?);
    Ok(res.into_response())
}

// --- pairing

async fn pairing(State(app): Shared) -> Reply {
    let code = auth::code();
    *app.pairing.lock().unwrap() = Some((code.clone(), now() + 600, 6));
    Ok(Json(json!({"code": format!("{}-{}", &code[..4], &code[4..]), "seconds": 600})))
}

#[derive(Deserialize)]
struct Pair {
    code: String,
    name: String,
}
async fn pair(State(app): Shared, Json(p): Json<Pair>) -> Reply {
    let good = {
        let mut slot = app.pairing.lock().unwrap();
        match slot.as_mut() {
            Some((code, end, tries)) if *end > now() && *tries > 0 => {
                *tries -= 1;
                auth::same(code, &auth::clean_code(&p.code))
            }
            _ => false,
        }
        .then(|| slot.take())
        .is_some()
    };
    if !good {
        return no(StatusCode::FORBIDDEN, "code");
    }
    let token = auth::token();
    let (hash, name) = (auth::digest(&token), p.name.chars().take(80).collect::<String>());
    app.with(move |db| Ok(db.execute("INSERT INTO devices VALUES(?1,?2,?3,?3)", params![hash, name, now()])?)).await?;
    Ok(Json(json!({"token": token})))
}

async fn unpair(State(app): Shared, Param(id): Param<String>) -> Reply {
    if id.len() != 16 {
        return no(StatusCode::BAD_REQUEST, "device");
    }
    app.with(move |db| Ok(db.execute("DELETE FROM devices WHERE substr(hash,1,16)=?1", [id])?)).await?;
    Ok(Json(json!({"ok": true})))
}

// --- what the Mac sends

async fn manifest(State(app): Shared, Json(m): Json<sync::Manifest>) -> Reply {
    if m.check().is_err() {
        return no(StatusCode::BAD_REQUEST, "manifest");
    }
    let (current, inbox) = (app.dir.join("chat.db"), app.dir.join("inbox"));
    let missing = tokio::task::spawn_blocking(move || m.missing(&current, &inbox).into_iter().cloned().collect::<Vec<_>>()).await?;
    Ok(Json(json!({"missing": missing})))
}

async fn block(State(app): Shared, Param(hash): Param<String>, body: axum::body::Bytes) -> Reply {
    use sha2::Digest;
    if !sync::is_hash(&hash) || body.len() > sync::BLOCK || auth::hex(&sha2::Sha256::digest(&body)) != hash {
        return no(StatusCode::BAD_REQUEST, "block");
    }
    let inbox = app.dir.join("inbox");
    tokio::fs::write(inbox.join(format!("{hash}.part")), &body).await?;
    tokio::fs::rename(inbox.join(format!("{hash}.part")), inbox.join(hash)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn commit(State(app): Shared, Json(m): Json<sync::Manifest>) -> Reply {
    if m.check().is_err() {
        return no(StatusCode::BAD_REQUEST, "manifest");
    }
    let _one = app.importing.lock().await;
    let a = app.clone();
    let report = app
        .with(move |db| {
            let (current, inbox) = (a.dir.join("chat.db"), a.dir.join("inbox"));
            let new = m.assemble(&current, &inbox)?;
            let report = import::run(&new, db, now()).context("import")?;
            std::fs::rename(&new, &current)?;
            for f in std::fs::read_dir(&inbox)?.flatten() {
                let _ = std::fs::remove_file(f.path());
            }
            Ok(report)
        })
        .await?;
    println!("import: {} messages, {} new, {} deleted{}", report.messages, report.added, report.deleted, if report.suspicious { ", too many missing: nothing marked" } else { "" });
    Ok(Json(json!(report)))
}

/// Files we still want. The Mac checks by itself that each path is inside its Messages folder.
async fn wanted(State(app): Shared) -> Reply {
    Ok(Json(
        app.with(|db| {
            let keep = |k: &str| anyhow::Ok(store::get(db, k)?.as_deref() != Some("0"));
            let (photos, videos) = (keep("photos")?, keep("videos")?);
            let rows: Vec<Value> = db
                .prepare(
                    "SELECT guid,path,mime,sticker FROM files WHERE have=0 AND path IS NOT NULL
                     AND (?1 OR coalesce(mime,'image/') NOT LIKE 'image/%') AND (?2 OR coalesce(mime,'') NOT LIKE 'video/%') ORDER BY rowid DESC",
                )?
                .query_map(params![photos, videos], |r| {
                    Ok(json!({"id": r.get::<_, String>(0)?, "path": r.get::<_, String>(1)?, "mime": r.get::<_, Option<String>>(2)?, "sticker": r.get::<_, bool>(3)?}))
                })?
                .collect::<Result<_, _>>()?;
            Ok(json!({"files": rows}))
        })
        .await?,
    ))
}

/// The preview comes first with its measures, the original last: only then is the file complete.
async fn receive(State(app): Shared, Param((guid, kind)): Param<(String, String)>, headers: HeaderMap, body: Body) -> Reply {
    if !sync::is_guid(&guid) || !["original", "preview"].contains(&kind.as_str()) {
        return no(StatusCode::BAD_REQUEST, "file");
    }
    let text = |k: &str| headers.get(k).and_then(|v| v.to_str().ok()).map(String::from);
    let length: Option<u64> = text("content-length").and_then(|v| v.parse().ok());
    let path = app.file(&guid, &kind);
    tokio::fs::create_dir_all(path.parent().context("folder")?).await?;
    let part = path.with_extension(format!("{kind}.part"));
    let mut out = tokio::fs::File::create(&part).await?;
    let (mut stream, mut size) = (body.into_data_stream(), 0u64);
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        size += chunk.len() as u64;
        out.write_all(&chunk).await?;
    }
    out.sync_all().await?;
    if size == 0 || length.is_some_and(|l| l != size) {
        let _ = tokio::fs::remove_file(&part).await;
        return no(StatusCode::BAD_REQUEST, "cut");
    }
    tokio::fs::rename(&part, &path).await?;
    let number = |k: &str| text(k).and_then(|v| v.parse::<f64>().ok());
    let (w, h, seconds, bars) = (number("x-width"), number("x-height"), number("x-seconds"), text("x-bars").filter(|b| b.len() < 400));
    let mime = text("content-type").filter(|m| shown(m));
    app.with(move |db| {
        let n = db.execute(
            "UPDATE files SET width=coalesce(?2,width),height=coalesce(?3,height),seconds=coalesce(?4,seconds),bars=coalesce(?5,bars),
             preview=CASE WHEN ?6 THEN ?7 ELSE preview END, mime=CASE WHEN ?6 THEN mime ELSE coalesce(mime,?7) END,
             have=CASE WHEN ?6 THEN have ELSE 1 END, size=CASE WHEN ?6 THEN size ELSE ?8 END WHERE guid=?1",
            params![guid, w.map(|v| v as i64), h.map(|v| v as i64), seconds, bars, kind == "preview", mime, size as i64],
        )?;
        if n == 1 && kind == "original" {
            store::bump(db)?;
        }
        Ok(())
    })
    .await?;
    Ok(Json(json!({"ok": true})))
}

#[derive(Deserialize)]
struct Person {
    id: String,
    name: String,
    phones: Vec<String>,
    emails: Vec<String>,
    birthday: Option<String>,
    /// JPEG, in base64.
    photo: Option<String>,
}
async fn contacts(State(app): Shared, Json(people): Json<Vec<Person>>) -> Reply {
    use argon2::password_hash::Encoding;
    let n = people.len();
    app.with(move |db| {
        let tx = db.transaction()?;
        tx.execute("DELETE FROM contacts", [])?;
        for p in &people {
            let photo = p.photo.as_deref().map(|b| b.trim_end_matches('=')).and_then(|b| {
                let mut buf = vec![0; b.len()];
                Some(Encoding::B64.decode(b, &mut buf).ok()?.to_vec()).filter(|d| d.starts_with(&[0xFF, 0xD8]))
            });
            tx.execute(
                "INSERT OR REPLACE INTO contacts VALUES(?1,?2,?3,?4,?5,?6)",
                params![&auth::digest(&p.id)[..24], p.name, serde_json::to_string(&p.phones)?, serde_json::to_string(&p.emails)?, p.birthday, photo],
            )?;
        }
        store::bump(&tx)?;
        Ok(tx.commit()?)
    })
    .await?;
    println!("contacts: {n}");
    Ok(Json(json!({"contacts": n})))
}

// --- the page

async fn page(req: Request) -> Response {
    macro_rules! web {
        ($($name:literal => $mime:literal),*) => {
            match req.uri().path().trim_start_matches('/') {
                "" => return ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], include_str!("../../web/index.html").replacen("<html", "<html data-live", 1)).into_response(),
                "inter.woff2" => return ([(header::CONTENT_TYPE, "font/woff2"), (header::CACHE_CONTROL, "max-age=604800")], include_bytes!("../../web/inter.woff2").as_slice()).into_response(),
                // the invented conversations stay out of the real site
                "data.js" => Some(("text/javascript", "const C=[];")),
                $($name => Some(($mime, include_str!(concat!("../../web/", $name)))),)*
                _ => None,
            }
        };
    }
    let found = web!("style.css" => "text/css", "langues.js" => "text/javascript", "fond.js" => "text/javascript",
        "effets.js" => "text/javascript", "serveur.js" => "text/javascript", "app.js" => "text/javascript");
    match found {
        Some((mime, body)) => ([(header::CONTENT_TYPE, mime), (header::CACHE_CONTROL, "no-cache")], body).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let dir = PathBuf::from(std::env::var("IMWASSAGE_DATA").unwrap_or_else(|_| "data".into()));
    std::fs::create_dir_all(dir.join("inbox"))?;
    std::fs::create_dir_all(dir.join("files"))?;
    let db = store::open(&dir.join("archive.db"))?;
    match std::env::args().nth(1).as_deref() {
        // forgotten password: a new setup code, and every browser is signed out
        Some("reset") => {
            db.execute_batch("DELETE FROM meta WHERE key IN ('password','setup'); DELETE FROM sessions;")?;
        }
        Some(other) if other != "serve" => anyhow::bail!("unknown command {other}: use serve or reset"),
        _ => {}
    }
    if store::get(&db, "password")?.is_none() {
        let code = match store::get(&db, "setup")? {
            Some(c) => c,
            None => {
                let c = auth::code();
                store::set(&db, "setup", &c)?;
                c
            }
        };
        println!("setup code: {}-{}", &code[..4], &code[4..]);
    }
    if std::env::args().nth(1).as_deref() == Some("reset") {
        return Ok(());
    }
    let app = Arc::new(App { dir, db: Mutex::new(db), pairing: Mutex::new(None), failures: Mutex::new((0, 0)), importing: tokio::sync::Mutex::new(()) });
    let read = Router::new()
        .route("/api/status", get(status))
        .route("/api/options", post(options))
        .route("/api/conversations", get(conversations))
        .route("/api/conversations/{id}", get(messages))
        .route("/api/conversations/{id}/look", post(look))
        .route("/api/conversations/{id}/photo", put(look_photo).layer(DefaultBodyLimit::max(20 * 1024 * 1024)))
        .route("/api/search", get(search))
        .route("/api/portraits/{id}", get(portrait))
        .route("/api/files/{guid}/{kind}", get(file))
        .route("/api/pairing", post(pairing))
        .route("/api/devices/{id}", axum::routing::delete(unpair))
        .route_layer(middleware::from_fn_with_state(app.clone(), browser));
    let write = Router::new()
        .route("/api/sync/manifest", post(manifest))
        .route("/api/sync/blocks/{hash}", put(block))
        .route("/api/sync/commit", post(commit))
        .route("/api/sync/files", get(wanted))
        .route("/api/sync/files/{guid}/{kind}", put(receive))
        .route("/api/sync/contacts", post(contacts))
        .route_layer(middleware::from_fn_with_state(app.clone(), mac))
        .layer(DefaultBodyLimit::max(64 * 1024 * 1024));
    let router = Router::new()
        .route("/api/hello", get(hello))
        .route("/api/setup", post(setup))
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/pair", post(pair))
        .merge(read)
        .merge(write)
        .fallback(page)
        .layer(middleware::from_fn(armour))
        .layer(tower_http::compression::CompressionLayer::new())
        .with_state(app);
    let address = std::env::var("IMWASSAGE_LISTEN").unwrap_or_else(|_| "0.0.0.0:8080".into());
    println!("listening on {address}");
    axum::serve(tokio::net::TcpListener::bind(&address).await?, router)
        .with_graceful_shutdown(async {
            let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("signal");
            tokio::select! { _ = term.recv() => {}, _ = tokio::signal::ctrl_c() => {} }
        })
        .await?;
    Ok(())
}
