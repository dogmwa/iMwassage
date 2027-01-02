mod accounts;
mod auth;
mod backup;
mod import;
mod mail;
mod oidc;
mod push;
mod store;
mod sync;
mod view;

use accounts::Me;
use anyhow::Context;
use axum::{
    Extension, Json, Router,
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
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::io::AsyncWriteExt;
use tower::ServiceExt;

struct App {
    dir: PathBuf,
    accounts: Arc<Mutex<Connection>>,
    /// One archive per account, opened when needed.
    archives: Mutex<HashMap<i64, Arc<Mutex<Connection>>>>,
    /// Pairing codes: account, and end of validity.
    pairing: Mutex<HashMap<String, (i64, i64)>>,
    /// Failed attempts for each name: count, and when the last one happened.
    failures: Mutex<HashMap<String, (u32, i64)>>,
    /// People gone to the single sign-on page, by state.
    trips: Mutex<HashMap<String, oidc::Trip>>,
    importing: tokio::sync::Mutex<()>,
    /// Says which account has something new, to the pages that are open.
    live: tokio::sync::broadcast::Sender<i64>,
    /// Becomes true when the server stops: open pages must let it go.
    stopping: tokio::sync::watch::Receiver<bool>,
    /// Backups asked from the page, by link: they wait there for the download.
    backups: Mutex<HashMap<String, Backup>>,
}

#[derive(Clone)]
struct Backup {
    user: i64,
    password: String,
    files: bool,
    until: i64,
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

/// Runs database work away from the async threads.
async fn work<T: Send + 'static>(db: Arc<Mutex<Connection>>, f: impl FnOnce(&mut Connection) -> anyhow::Result<T> + Send + 'static) -> Result<T, Fail> {
    Ok(tokio::task::spawn_blocking(move || f(&mut db.lock().unwrap_or_else(|e| e.into_inner()))).await??)
}

impl App {
    async fn with<T: Send + 'static>(&self, f: impl FnOnce(&mut Connection) -> anyhow::Result<T> + Send + 'static) -> Result<T, Fail> {
        work(self.accounts.clone(), f).await
    }
    fn home(&self, user: i64) -> PathBuf {
        accounts::folder(&self.dir, user)
    }
    /// The archive of this account, and of no one else.
    async fn mine<T: Send + 'static>(&self, me: &Me, f: impl FnOnce(&mut Connection) -> anyhow::Result<T> + Send + 'static) -> Result<T, Fail> {
        work(self.archive(me.user)?, f).await
    }
    fn archive(&self, user: i64) -> Result<Arc<Mutex<Connection>>, Fail> {
        let mut all = self.archives.lock().unwrap();
        if let Some(db) = all.get(&user) {
            return Ok(db.clone());
        }
        std::fs::create_dir_all(self.home(user).join("inbox"))?;
        let db = Arc::new(Mutex::new(store::open(&self.home(user).join("archive.db"))?));
        all.insert(user, db.clone());
        Ok(db)
    }
    /// The pages of this account read again what changed.
    fn changed(&self, user: i64) {
        let _ = self.live.send(user);
    }
    /// Too many wrong answers for this name lately. The last entry counts everyone together.
    fn blocked(&self, who: &str) -> bool {
        let f = self.failures.lock().unwrap();
        let over = |k: &str, max: u32| f.get(k).is_some_and(|(n, at)| *n >= max && now() - at < 60);
        over(&who.to_lowercase(), 8) || over("\n", 100)
    }
    fn failed(&self, who: &str, wrong: bool) {
        let mut f = self.failures.lock().unwrap();
        f.retain(|_, (_, at)| now() - *at < 600);
        if !wrong {
            f.remove(&who.to_lowercase());
            return;
        }
        for k in [who.to_lowercase().chars().take(80).collect::<String>(), "\n".into()] {
            let e = f.entry(k).or_insert((0, 0));
            *e = (e.0 + 1, now());
        }
    }
    fn file(&self, user: i64, guid: &str, kind: &str) -> PathBuf {
        backup::file(&self.home(user), guid, kind)
    }
    /// The last copy sent by this Mac, and where its blocks wait.
    fn copy(&self, me: &Me) -> (PathBuf, PathBuf) {
        let home = self.home(me.user);
        (home.join(format!("chat-{}.db", me.device)), home.join("inbox"))
    }
    async fn mail(&self) -> Result<Option<mail::Settings>, Fail> {
        self.with(|db| Ok(store::get(db, "mail")?.and_then(|m| serde_json::from_str(&m).ok()))).await
    }
    async fn sso(&self) -> Result<Option<oidc::Settings>, Fail> {
        self.with(|db| Ok(store::get(db, "sso")?.and_then(|m| serde_json::from_str(&m).ok()))).await
    }
    /// False when the administrator wants single sign-on only.
    async fn passwords(&self) -> Result<bool, Fail> {
        Ok(self.sso().await?.is_none_or(|s| s.password))
    }
    /// Sends without making anyone wait. Problems go to the log.
    async fn write(&self, to: Option<String>, lang: String, letter: mail::Letter) -> Result<(), Fail> {
        if let (Some(m), Some(to)) = (self.mail().await?, to) {
            tokio::spawn(async move {
                if let Err(e) = m.send(&to, &lang, &letter).await {
                    eprintln!("mail: {e:#}");
                }
            });
        }
        Ok(())
    }
}

fn cookie(headers: &HeaderMap) -> Option<&str> {
    cookie_named(headers, "imwassage=")
}
fn cookie_named<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| c.trim().strip_prefix(name))
}

// --- doors: one for browsers, one for Macs

async fn browser(State(app): Shared, mut req: Request, next: Next) -> Reply<Response> {
    let Some(token) = cookie(req.headers()).map(String::from) else {
        return no(StatusCode::UNAUTHORIZED, "sign-in");
    };
    let Some(me) = app.with(move |db| accounts::who(db, "sessions", &token, now())).await? else {
        return no(StatusCode::UNAUTHORIZED, "sign-in");
    };
    req.extensions_mut().insert(me);
    Ok(next.run(req).await)
}

async fn mac(State(app): Shared, mut req: Request, next: Next) -> Reply<Response> {
    let token = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok()?.strip_prefix("Bearer ").map(String::from));
    let Some(token) = token else { return no(StatusCode::UNAUTHORIZED, "pair") };
    let Some(me) = app.with(move |db| accounts::who(db, "devices", &token, now())).await? else {
        return no(StatusCode::UNAUTHORIZED, "pair");
    };
    req.extensions_mut().insert(me);
    Ok(next.run(req).await)
}

async fn admin(Extension(me): Extension<Me>, req: Request, next: Next) -> Reply<Response> {
    if me.admin {
        Ok(next.run(req).await)
    } else {
        no(StatusCode::FORBIDDEN, "admin")
    }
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
        (
            "content-security-policy",
            "default-src 'self'; img-src 'self' blob: data:; media-src 'self' blob:; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'; object-src 'none'",
        ),
        ("x-content-type-options", "nosniff"),
        ("referrer-policy", "no-referrer"),
        ("x-robots-tag", "noindex"),
    ] {
        h.insert(k, HeaderValue::from_static(v));
    }
    h.entry("cache-control").or_insert(HeaderValue::from_static("no-store"));
    res
}

/// Version of the Mac app that goes with this server. An older app then says that it can be updated.
fn mac_version() -> &'static str {
    let plist = include_str!("../../mac/Info.plist");
    plist
        .split_once("CFBundleShortVersionString</key><string>")
        .and_then(|(_, r)| r.split_once('<'))
        .map_or("", |(v, _)| v)
}

/// The disk image of the Mac app, when it was there during the build.
const MAC_APP: Option<&[u8]> = include!(concat!(env!("OUT_DIR"), "/app.rs"));

fn disk_image(app: &'static [u8]) -> Response {
    let name = format!("attachment; filename=\"iMwassage-{}.dmg\"", mac_version());
    (
        [
            (header::CONTENT_TYPE, "application/x-apple-diskimage".to_string()),
            (header::CONTENT_DISPOSITION, name),
        ],
        app,
    )
        .into_response()
}

/// For people. Without the app inside, they go where the project keeps it.
async fn mac_app() -> Response {
    match MAC_APP {
        Some(app) => disk_image(app),
        None => axum::response::Redirect::temporary(concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest")).into_response(),
    }
}

/// For the app, which updates itself.
async fn mac_update() -> Reply<Response> {
    MAC_APP.map(disk_image).map_or_else(|| no(StatusCode::NOT_FOUND, "app"), Ok)
}

// --- signing in

fn safe(headers: &HeaderMap) -> &'static str {
    if headers.get("x-forwarded-proto").is_some_and(|v| v == "https") {
        "; Secure"
    } else {
        ""
    }
}

fn session_cookie(token: &str, headers: &HeaderMap) -> String {
    format!(
        "imwassage={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}{}",
        auth::SESSION_SECONDS,
        safe(headers)
    )
}

fn signed_in(token: &str, headers: &HeaderMap) -> Response {
    ([(header::SET_COOKIE, session_cookie(token, headers))], Json(json!({"ok": true}))).into_response()
}

/// What the sign-in page needs to know. `one` means a single account: no name to ask for.
async fn hello(State(app): Shared, headers: HeaderMap) -> Reply {
    let token = cookie(&headers).map(String::from);
    let sso = app.sso().await?;
    let (n, signed, mail) = app
        .with(move |db| {
            let signed = match token {
                Some(t) => accounts::who(db, "sessions", &t, now())?.is_some(),
                None => false,
            };
            Ok((accounts::count(db)?, signed, store::get(db, "mail")?.is_some()))
        })
        .await?;
    Ok(Json(
        json!({"app": "imwassage", "version": env!("CARGO_PKG_VERSION"), "ready": n > 0, "one": n == 1, "signed": signed, "mail": mail, "sso": sso.as_ref().map(|s| &s.name), "password": sso.as_ref().is_none_or(|s| s.password), "mac": mac_version()}),
    ))
}

#[derive(Deserialize)]
struct Login {
    #[serde(default)]
    name: String,
    password: String,
}
async fn login(State(app): Shared, headers: HeaderMap, Json(l): Json<Login>) -> Reply<Response> {
    if !app.passwords().await? {
        return no(StatusCode::FORBIDDEN, "sso-only");
    }
    if app.blocked(&l.name) {
        return no(StatusCode::TOO_MANY_REQUESTS, "wait");
    }
    let name = l.name.clone();
    let found = app.with(move |db| accounts::find(db, &name)).await?;
    let good = tokio::task::spawn_blocking(move || match found {
        Some(u) => auth::check_password(&u.password, &l.password).then_some(u.id),
        None => {
            // same time as a real check, so that names cannot be guessed
            let _ = auth::hash(&l.password);
            None
        }
    })
    .await?;
    app.failed(&l.name, good.is_none());
    let Some(user) = good else { return no(StatusCode::FORBIDDEN, "password") };
    let token = app.with(move |db| accounts::open_session(db, user, now())).await?;
    Ok(signed_in(&token, &headers))
}

#[derive(Deserialize)]
struct Join {
    ticket: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    password: String,
    #[serde(default)]
    lang: String,
}
fn email(typed: &str) -> Result<Option<String>, Fail> {
    match typed.trim() {
        "" => Ok(None),
        t if t.parse::<lettre::Address>().is_ok() => Ok(Some(t.into())),
        _ => Err(Fail(StatusCode::BAD_REQUEST, "email".into())),
    }
}

/// What a link or a code is for: a new account, or a new password for the one it names.
async fn ticket(State(app): Shared, Json(j): Json<Join>) -> Reply {
    if app.blocked("\t") {
        return no(StatusCode::TOO_MANY_REQUESTS, "wait");
    }
    let found = app
        .with(move |db| {
            Ok(match accounts::read_ticket(db, &j.ticket, now())? {
                Some((Some(id), _)) => accounts::by_id(db, id)?.map(|u| json!({"name": u.name, "new": false})),
                Some((None, email)) => Some(json!({"email": email, "new": true})),
                None => None,
            })
        })
        .await?;
    app.failed("\t", found.is_none());
    found.map(Json).map_or_else(|| no(StatusCode::FORBIDDEN, "ticket"), Ok)
}

/// Uses it.
async fn join(State(app): Shared, headers: HeaderMap, Json(j): Json<Join>) -> Reply<Response> {
    if app.blocked("\t") {
        return no(StatusCode::TOO_MANY_REQUESTS, "wait");
    }
    if j.password.chars().count() < 8 {
        return no(StatusCode::BAD_REQUEST, "short");
    }
    let mail = email(&j.email)?;
    let open = app.passwords().await?;
    let done = app
        .with(move |db| {
            let Some((user, _)) = accounts::read_ticket(db, &j.ticket, now())? else {
                return Ok(Err("ticket"));
            };
            let tx = db.transaction()?;
            let id = match user {
                Some(id) => {
                    accounts::set_password(&tx, id, &j.password, "")?;
                    id
                }
                None => {
                    if !open {
                        return Ok(Err("sso-only"));
                    }
                    if !accounts::good_name(j.name.trim()) {
                        return Ok(Err("name"));
                    }
                    if accounts::taken(&tx, j.name.trim(), mail.as_deref(), 0)? {
                        return Ok(Err("taken"));
                    }
                    accounts::add(
                        &tx,
                        j.name.trim(),
                        mail.as_deref(),
                        Some(&j.password),
                        if j.lang == "fr" { "fr" } else { "en" },
                        now(),
                    )?
                }
            };
            accounts::use_ticket(&tx, &j.ticket)?;
            let token = accounts::open_session(&tx, id, now())?;
            tx.commit()?;
            Ok(Ok(token))
        })
        .await?;
    app.failed("\t", matches!(done, Err("ticket")));
    match done {
        Ok(t) => Ok(signed_in(&t, &headers)),
        Err(why) => no(StatusCode::FORBIDDEN, why),
    }
}

/// Always the same answer, whether the account exists or not.
async fn forgot(State(app): Shared, Json(l): Json<HashMap<String, String>>) -> Reply {
    let who = l.get("name").cloned().unwrap_or_default();
    let key = format!("\u{b}{who}");
    if app.blocked("\r") || app.failures.lock().unwrap().contains_key(&key.to_lowercase()) {
        return no(StatusCode::TOO_MANY_REQUESTS, "wait");
    }
    app.failures.lock().unwrap().insert(key.to_lowercase(), (1, now()));
    app.failed("\r", true);
    if !app.passwords().await? {
        return no(StatusCode::FORBIDDEN, "sso-only");
    }
    let Some(mail) = app.mail().await? else {
        return no(StatusCode::BAD_REQUEST, "mail");
    };
    let secret = auth::token();
    let link = format!("{}/#ticket={secret}", mail.url);
    let found = app
        .with(move |db| {
            let Some(u) = accounts::find(db, &who)?.filter(|u| u.email.is_some()) else {
                return Ok(None);
            };
            accounts::ticket(db, &secret, Some(u.id), None, now() + 3600)?;
            Ok(Some((u.email, u.lang)))
        })
        .await?;
    if let Some((to, lang)) = found {
        app.write(to, lang, mail::Letter::Password(link)).await?;
    }
    Ok(Json(json!({"ok": true})))
}

// --- single sign-on. These addresses are outside /api, because people come back to them from another site.

/// Back to the page, which says what went wrong.
fn sorry(why: &str) -> Response {
    axum::response::Redirect::to(&format!("/#sso={why}")).into_response()
}

#[derive(Deserialize)]
struct Leave {
    #[serde(default)]
    ticket: String,
    #[serde(default)]
    link: bool,
    #[serde(default)]
    lang: String,
}
async fn sso_leave(State(app): Shared, headers: HeaderMap, Query(q): Query<Leave>) -> Reply<Response> {
    let Some(sso) = app.sso().await? else { return Ok(sorry("off")) };
    let mut link = None;
    if q.link {
        // only from our own settings page
        let here = headers.get("sec-fetch-site").is_none_or(|v| v == "same-origin");
        let token = cookie(&headers).filter(|_| here).map(String::from);
        if let Some(t) = token {
            link = app.with(move |db| accounts::who(db, "sessions", &t, now())).await?.map(|m| m.user);
        }
        if link.is_none() {
            return Ok(sorry("refused"));
        }
    }
    let state = auth::token();
    let invitation = Some(q.ticket).filter(|t| !t.is_empty());
    let (to, trip) = match sso.start(&state, invitation, link, q.lang == "fr", now() + 600).await {
        Ok(x) => x,
        Err(e) => {
            eprintln!("sso: {e:#}");
            return Ok(sorry("provider"));
        }
    };
    {
        let mut trips = app.trips.lock().unwrap();
        trips.retain(|_, t| t.until > now());
        if trips.len() >= 1000 {
            return Ok(sorry("wait"));
        }
        trips.insert(state.clone(), trip);
    }
    let c = format!("imwassage-sso={state}; Path=/sso; HttpOnly; SameSite=Lax; Max-Age=600{}", safe(&headers));
    Ok(([(header::SET_COOKIE, c)], axum::response::Redirect::to(&to)).into_response())
}

#[derive(Deserialize)]
struct Return {
    #[serde(default)]
    state: String,
    #[serde(default)]
    code: String,
}
async fn sso_return(State(app): Shared, headers: HeaderMap, Query(q): Query<Return>) -> Reply<Response> {
    // the same browser must come back, and only once
    let same = !q.state.is_empty() && cookie_named(&headers, "imwassage-sso=") == Some(q.state.as_str());
    let trip = if same { app.trips.lock().unwrap().remove(&q.state) } else { None };
    let (Some(trip), Some(sso)) = (trip.filter(|t| t.until > now()), app.sso().await?) else {
        return Ok(sorry("late"));
    };
    if q.code.is_empty() {
        return Ok(sorry("refused"));
    }
    let guest = match sso.finish(&trip, &q.code, now()).await {
        Ok(g) => g,
        Err(e) => {
            eprintln!("sso: {e:#}");
            return Ok(sorry("provider"));
        }
    };
    let done = app
        .with(move |db| {
            let tx = db.transaction()?;
            let found = accounts::welcome(&tx, &guest, trip.link, trip.invitation.as_deref(), if trip.french { "fr" } else { "en" }, now())?;
            let token = match found {
                Ok(id) => Ok(accounts::open_session(&tx, id, now())?),
                Err(why) => Err(why),
            };
            tx.commit()?;
            Ok(token)
        })
        .await?;
    Ok(match done {
        Ok(token) => ([(header::SET_COOKIE, session_cookie(&token, &headers))], axum::response::Redirect::to("/")).into_response(),
        Err(why) => sorry(why),
    })
}

/// The secret stays here, like the password of the mail server.
async fn sso_get(State(app): Shared) -> Reply {
    Ok(Json(app.sso().await?.map_or(
        Value::Null,
        |s| json!({"name": s.name, "issuer": s.issuer, "client": s.client, "secret": !s.secret.is_empty(), "url": s.url, "password": s.password}),
    )))
}

/// Kept only if the provider answers. No issuer: no more single sign-on.
async fn sso_set(State(app): Shared, Extension(me): Extension<Me>, Json(v): Json<Value>) -> Reply {
    if v["issuer"].as_str().unwrap_or("").trim().is_empty() {
        let only = app
            .with(|db| Ok(db.query_row("SELECT count(*) FROM users WHERE password=''", [], |r| r.get::<_, i64>(0))?))
            .await?;
        if only > 0 {
            // they would be locked out
            return no(StatusCode::BAD_REQUEST, "sso-people");
        }
        app.with(|db| Ok(db.execute("DELETE FROM meta WHERE key='sso'", [])?)).await?;
        return Ok(Json(json!({"ok": true})));
    }
    let Ok(mut s) = serde_json::from_value::<oidc::Settings>(v) else {
        return no(StatusCode::BAD_REQUEST, "sso-fields");
    };
    if let Err(e) = s.check().await {
        return Err(Fail(StatusCode::BAD_REQUEST, format!("sso-fields: {e:#}")));
    }
    if s.secret.is_empty() {
        // never send a known secret to another provider
        s.secret = app
            .sso()
            .await?
            .filter(|o| o.issuer == s.issuer && o.client == s.client)
            .map(|o| o.secret)
            .unwrap_or_default();
    }
    if !s.password {
        let mine = app.with(move |db| accounts::by_id(db, me.user)).await?.and_then(|u| u.sso);
        if !mine.is_some_and(|k| k.starts_with(&format!("{} ", s.issuer))) {
            return no(StatusCode::BAD_REQUEST, "sso-first");
        }
    }
    let text = serde_json::to_string(&s)?;
    app.with(move |db| store::set(db, "sso", &text)).await?;
    Ok(Json(json!({"ok": true})))
}

// --- my account

#[derive(Deserialize)]
struct Account {
    name: Option<String>,
    email: Option<String>,
    password: Option<String>,
    lang: Option<String>,
    #[serde(default)]
    current: String,
}
/// The language follows alone; anything else asks for the current password.
async fn account(State(app): Shared, Extension(me): Extension<Me>, headers: HeaderMap, Json(a): Json<Account>) -> Reply {
    if let Some(lang) = a.lang.filter(|l| ["fr", "en"].contains(&l.as_str())) {
        app.with(move |db| Ok(db.execute("UPDATE users SET lang=?2 WHERE id=?1", params![me.user, lang])?))
            .await?;
    }
    if a.name.is_none() && a.email.is_none() && a.password.is_none() {
        return Ok(Json(json!({"ok": true})));
    }
    let key = format!("\u{c}{}", me.user);
    if app.blocked(&key) {
        return no(StatusCode::TOO_MANY_REQUESTS, "wait");
    }
    if a.password.as_ref().is_some_and(|p| p.chars().count() < 8) {
        return no(StatusCode::BAD_REQUEST, "short");
    }
    let mail = a.email.as_deref().map(email).transpose()?;
    let keep = cookie(&headers).unwrap_or("").to_string();
    let why = app
        .with(move |db| {
            let Some(u) = accounts::by_id(db, me.user)? else { return Ok("sign-in") };
            // an account opened by single sign-on has no password yet
            if !u.password.is_empty() && !auth::check_password(&u.password, &a.current) {
                return Ok("password");
            }
            let (name, mail) = (a.name.map_or(u.name, |n| n.trim().to_string()), mail.unwrap_or(u.email));
            if !accounts::good_name(&name) {
                return Ok("name");
            }
            if accounts::taken(db, &name, mail.as_deref(), me.user)? {
                return Ok("taken");
            }
            db.execute("UPDATE users SET name=?2,email=?3 WHERE id=?1", params![me.user, name, mail])?;
            if let Some(p) = a.password {
                accounts::set_password(db, me.user, &p, &keep)?;
            }
            Ok("")
        })
        .await?;
    app.failed(&key, why == "password");
    if why.is_empty() {
        Ok(Json(json!({"ok": true})))
    } else {
        no(StatusCode::FORBIDDEN, why)
    }
}

// --- for the administrator: people and mail. Never their messages.

async fn people(State(app): Shared) -> Reply {
    let list = app
        .with(|db| {
            Ok(db
                .prepare("SELECT id,name,email,admin,created,(SELECT count(*) FROM devices WHERE user=users.id),(SELECT max(seen) FROM devices WHERE user=users.id) FROM users ORDER BY id")?
                .query_map([], |r| {
                    Ok(json!({"id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?, "email": r.get::<_, Option<String>>(2)?, "admin": r.get::<_, bool>(3)?,
                        "created": r.get::<_, i64>(4)?, "macs": r.get::<_, i64>(5)?, "seen": r.get::<_, Option<i64>>(6)?}))
                })?
                .collect::<Result<Vec<Value>, _>>()?)
        })
        .await?;
    Ok(Json(Value::Array(list)))
}

/// Gives the link, and sends it too when there is an address and a mail server.
async fn invite(State(app): Shared, Extension(me): Extension<Me>, Json(l): Json<HashMap<String, String>>) -> Reply {
    let to = email(l.get("email").map_or("", |e| e))?;
    let (secret, mail) = (auth::token(), app.mail().await?);
    let link = format!("/#ticket={secret}");
    let (to2, sent) = (to.clone(), to.is_some() && mail.is_some());
    let lang = app
        .with(move |db| {
            accounts::ticket(db, &secret, None, to2.as_deref(), now() + 7 * 86400)?;
            Ok(accounts::by_id(db, me.user)?.map_or("en".into(), |u| u.lang))
        })
        .await?;
    if let Some(m) = mail {
        app.write(to, lang, mail::Letter::Invitation(m.url + &link)).await?;
    }
    Ok(Json(json!({"link": link, "sent": sent})))
}

async fn reset(State(app): Shared, Param(id): Param<i64>) -> Reply {
    let secret = auth::token();
    let link = format!("/#ticket={secret}");
    let known = app
        .with(move |db| {
            let known = accounts::by_id(db, id)?.is_some();
            if known {
                accounts::ticket(db, &secret, Some(id), None, now() + 86400)?;
            }
            Ok(known)
        })
        .await?;
    if known {
        Ok(Json(json!({"link": link})))
    } else {
        no(StatusCode::NOT_FOUND, "account")
    }
}

/// Removes the account with everything it had sent.
async fn remove(State(app): Shared, Extension(me): Extension<Me>, Param(id): Param<i64>) -> Reply {
    if id == me.user {
        return no(StatusCode::BAD_REQUEST, "self");
    }
    let _no_import = app.importing.lock().await;
    app.with(move |db| Ok(db.execute("DELETE FROM users WHERE id=?1", [id])?)).await?;
    app.pairing.lock().unwrap().retain(|_, (u, _)| *u != id);
    app.archives.lock().unwrap().remove(&id);
    let home = app.home(id);
    if home.exists() {
        tokio::fs::remove_dir_all(home).await?;
    }
    Ok(Json(json!({"ok": true})))
}

/// The password stays here: the page only learns that there is one.
async fn mail_get(State(app): Shared) -> Reply {
    Ok(Json(match app.mail().await? {
        Some(m) => {
            let set = !m.password.is_empty();
            json!({"host": m.host, "port": m.port, "security": m.security, "user": m.user, "password": set, "from": m.from, "url": m.url})
        }
        None => Value::Null,
    }))
}

/// Keeps the settings only if a test letter leaves. No host: no more mail.
async fn mail_set(State(app): Shared, Extension(me): Extension<Me>, Json(v): Json<Value>) -> Reply {
    if v["host"].as_str().unwrap_or("").trim().is_empty() {
        app.with(|db| Ok(db.execute("DELETE FROM meta WHERE key='mail'", [])?)).await?;
        return Ok(Json(json!({"ok": true})));
    }
    let Ok(mut m) = serde_json::from_value::<mail::Settings>(v) else {
        return no(StatusCode::BAD_REQUEST, "fields");
    };
    if let Err(e) = m.check() {
        return Err(Fail(StatusCode::BAD_REQUEST, format!("fields: {e}")));
    }
    if m.password.is_empty() && !m.user.is_empty() {
        // never send a known password to another server
        m.password = app
            .mail()
            .await?
            .filter(|o| o.host == m.host && o.user == m.user)
            .map(|o| o.password)
            .unwrap_or_default();
    }
    let Some(u) = app.with(move |db| accounts::by_id(db, me.user)).await? else {
        return no(StatusCode::UNAUTHORIZED, "sign-in");
    };
    let Some(to) = u.email else { return no(StatusCode::BAD_REQUEST, "no-email") };
    if let Err(e) = m.send(&to, &u.lang, &mail::Letter::Test).await {
        return Err(Fail(StatusCode::BAD_REQUEST, format!("smtp: {e:#}")));
    }
    let text = serde_json::to_string(&m)?;
    app.with(move |db| store::set(db, "mail", &text)).await?;
    Ok(Json(json!({"ok": true, "to": to})))
}

async fn logout(State(app): Shared, headers: HeaderMap) -> Reply {
    if let Some(t) = cookie(&headers).map(auth::digest) {
        app.with(move |db| Ok(db.execute("DELETE FROM sessions WHERE hash=?1", [t])?)).await?;
    }
    Ok(Json(json!({"ok": true})))
}

// --- reading

async fn status(State(app): Shared, Extension(me): Extension<Me>) -> Reply {
    let id = me.user;
    let (who, devices) = app
        .with(move |db| {
            let devices: Vec<Value> = db
                .prepare("SELECT hash,name,created,sent FROM devices WHERE user=?1 ORDER BY created")?
                .query_map([id], |r| {
                    let hash: String = r.get(0)?;
                    Ok(json!({"id": &hash[..16], "name": r.get::<_, String>(1)?, "created": r.get::<_, i64>(2)?, "seen": r.get::<_, i64>(3)?}))
                })?
                .collect::<Result<_, _>>()?;
            Ok((
                accounts::by_id(db, id)?
                    .map(|u| json!({"name": u.name, "email": u.email, "admin": u.admin, "password": !u.password.is_empty(), "sso": u.sso.is_some()})),
                devices,
            ))
        })
        .await?;
    Ok(Json(
        app.mine(&me, move |db| {
            let n = |k: &str| anyhow::Ok(store::get(db, k)?.and_then(|v| v.parse::<i64>().ok()));
            Ok(
                json!({"change": n("version")?.unwrap_or(0), "imported": n("imported")?, "me": who, "devices": devices,
                "photos": store::get(db, "photos")?.as_deref() != Some("0"), "videos": store::get(db, "videos")?.as_deref() != Some("0")}),
            )
        })
        .await?,
    ))
}

async fn options(State(app): Shared, Extension(me): Extension<Me>, Json(o): Json<HashMap<String, bool>>) -> Reply {
    app.mine(&me, move |db| {
        for (k, v) in o.iter().filter(|(k, _)| ["photos", "videos"].contains(&k.as_str())) {
            store::set(db, k, if *v { "1" } else { "0" })?;
        }
        Ok(())
    })
    .await?;
    Ok(Json(json!({"ok": true})))
}

async fn conversations(State(app): Shared, Extension(me): Extension<Me>) -> Reply {
    Ok(Json(app.mine(&me, |db| view::conversations(db, &view::Book::load(db)?)).await?))
}

async fn messages(State(app): Shared, Extension(me): Extension<Me>, Param(id): Param<i64>, Query(p): Query<view::Page>) -> Reply {
    let found = app.mine(&me, move |db| view::messages(db, &view::Book::load(db)?, id, &p)).await?;
    found.map(Json).map_or_else(|| no(StatusCode::NOT_FOUND, "conversation"), Ok)
}

async fn search(State(app): Shared, Extension(me): Extension<Me>, Query(q): Query<view::Query>) -> Reply {
    Ok(Json(app.mine(&me, move |db| view::search(db, &view::Book::load(db)?, &q)).await?))
}

async fn writers(State(app): Shared, Extension(me): Extension<Me>) -> Reply {
    Ok(Json(app.mine(&me, |db| view::people(db, &view::Book::load(db)?)).await?))
}

/// One line each time something changes. The page then asks what, with its own right to read.
async fn live(State(app): Shared, Extension(me): Extension<Me>) -> impl IntoResponse {
    use axum::response::sse::{Event, KeepAlive, Sse};
    use tokio::sync::broadcast::error::RecvError;
    let lines = futures_util::stream::unfold((app.live.subscribe(), app.stopping.clone()), move |(mut news, mut stop)| async move {
        loop {
            tokio::select! {
                n = news.recv() => match n {
                    Ok(user) if user != me.user => {}
                    // late by a few lines: one is enough to catch up
                    Ok(_) | Err(RecvError::Lagged(_)) => return Some((Ok::<_, std::convert::Infallible>(Event::default().data("change")), (news, stop))),
                    Err(RecvError::Closed) => return None,
                },
                _ = stop.changed() => return None,
            }
        }
    });
    // a proxy must not keep the lines for itself
    (
        [("x-accel-buffering", "no")],
        Sse::new(lines.fuse()).keep_alive(KeepAlive::new().interval(std::time::Duration::from_secs(25))),
    )
}

// --- notifications

async fn push_key(State(app): Shared) -> Reply {
    Ok(Json(json!({"key": app.with(|db| Ok(push::Key::load(db)?.public())).await?})))
}

async fn push_on(State(app): Shared, headers: HeaderMap, Json(t): Json<push::Target>) -> Reply {
    if t.check().is_err() {
        return no(StatusCode::BAD_REQUEST, "push");
    }
    let session = auth::digest(cookie(&headers).unwrap_or_default());
    app.with(move |db| push::save(db, &session, &t)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn push_off(State(app): Shared, Extension(me): Extension<Me>, Json(v): Json<Value>) -> Reply {
    let endpoint = v["endpoint"].as_str().unwrap_or("").to_string();
    app.with(move |db| {
        Ok(db.execute(
            "DELETE FROM pushes WHERE endpoint=?1 AND session IN (SELECT hash FROM sessions WHERE user=?2)",
            params![endpoint, me.user],
        )?)
    })
    .await?;
    Ok(Json(json!({"ok": true})))
}

/// Tells the browsers that asked for it. Problems go to the log and hold nobody back.
async fn notify(app: Arc<App>, me: Me, fresh: Vec<String>) -> Result<(), Fail> {
    let user = me.user;
    let targets = app.with(move |db| push::targets(db, user)).await?;
    if targets.is_empty() {
        return Ok(());
    }
    let key = app.with(push_load).await?;
    let news = app.mine(&me, move |db| view::news(db, &view::Book::load(db)?, &fresh)).await?;
    for t in targets {
        for w in push::words(&news, &t.lang) {
            match push::send(&key, &t, &w, now()).await {
                Ok(true) => {}
                Ok(false) => {
                    let gone = t.endpoint.clone();
                    app.with(move |db| Ok(db.execute("DELETE FROM pushes WHERE endpoint=?1", [gone])?)).await?;
                    break;
                }
                Err(e) => eprintln!("notification: {e:#}"),
            }
        }
    }
    Ok(())
}
fn push_load(db: &mut Connection) -> anyhow::Result<push::Key> {
    push::Key::load(db)
}

// --- backup

async fn backup_size(State(app): Shared, Extension(me): Extension<Me>) -> Reply {
    Ok(Json(
        app.mine(&me, |db| {
            let n = |sql: &str| db.query_row(sql, [], |r| r.get::<_, i64>(0));
            Ok(
                json!({"messages": n("SELECT page_count*page_size FROM pragma_page_count, pragma_page_size")?, "files": n("SELECT coalesce(sum(size),0) FROM files WHERE have=1")?}),
            )
        })
        .await?,
    ))
}

#[derive(Deserialize)]
struct Wish {
    password: String,
    #[serde(default)]
    files: bool,
}
/// Gives a link good for ten minutes, in this browser only. The password never appears in an address.
async fn backup_ask(State(app): Shared, Extension(me): Extension<Me>, Json(w): Json<Wish>) -> Reply {
    if w.password.chars().count() < 12 {
        return no(StatusCode::BAD_REQUEST, "short12");
    }
    let token = auth::token();
    let mut all = app.backups.lock().unwrap();
    all.retain(|_, b| b.user != me.user && b.until > now());
    all.insert(
        token.clone(),
        Backup {
            user: me.user,
            password: w.password,
            files: w.files,
            until: now() + 600,
        },
    );
    Ok(Json(json!({"link": format!("/api/backup/{token}")})))
}

/// Hands what is written to the browser, piece by piece. If the browser leaves, writing stops.
struct Pipe(tokio::sync::mpsc::Sender<std::io::Result<Vec<u8>>>);
impl std::io::Write for Pipe {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.0.blocking_send(Ok(b.to_vec())).map_err(|_| std::io::ErrorKind::BrokenPipe)?;
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

async fn backup_get(State(app): Shared, Extension(me): Extension<Me>, Param(token): Param<String>) -> Reply<Response> {
    let found = app
        .backups
        .lock()
        .unwrap()
        .get(&token)
        .filter(|b| b.user == me.user && b.until > now())
        .cloned();
    let Some(b) = found else { return no(StatusCode::NOT_FOUND, "backup") };
    let (db, home) = (app.archive(me.user)?, app.home(me.user));
    let (tx, rx) = tokio::sync::mpsc::channel(4);
    tokio::task::spawn_blocking(move || {
        let out = std::io::BufWriter::with_capacity(256 * 1024, Pipe(tx.clone()));
        if let Err(e) = backup::write(&db, &home, b.files, &b.password, out) {
            eprintln!("backup: {e:#}");
            // cuts the download: a part of a backup must not look like a whole one
            let _ = tx.blocking_send(Err(std::io::Error::other("backup")));
        }
    });
    let body = futures_util::stream::unfold(rx, |mut rx| async move { rx.recv().await.map(|b| (b, rx)) }).fuse();
    let day = day_of(now());
    Ok((
        [
            (header::CONTENT_TYPE, "application/octet-stream".to_string()),
            // nothing to gain from compressing what is encrypted
            (header::CONTENT_ENCODING, "identity".to_string()),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"iMwassage-{day}.tar.age\"")),
        ],
        Body::from_stream(body),
    )
        .into_response())
}

/// 2027-01-31, without a library for it.
fn day_of(now: i64) -> String {
    let z = now.div_euclid(86400) + 719468;
    let (era, doe) = (z.div_euclid(146097), z.rem_euclid(146097));
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + i64::from(m <= 2))
}

// --- looks

#[derive(Deserialize)]
struct Look {
    background: Option<String>,
}
async fn look(State(app): Shared, Extension(me): Extension<Me>, Param(id): Param<i64>, Json(l): Json<Look>) -> Reply {
    let b = l.background.filter(|b| ["aurore", "ciel", "eau", "couleur", "photo"].contains(&b.as_str()));
    app.mine(&me, move |db| {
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
async fn look_photo(State(app): Shared, Extension(me): Extension<Me>, Param(id): Param<i64>, body: axum::body::Bytes) -> Reply {
    let mime = match body.get(..12) {
        Some([0xFF, 0xD8, ..]) => "image/jpeg",
        Some([0x89, b'P', b'N', b'G', ..]) => "image/png",
        Some([b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P']) => "image/webp",
        _ => return no(StatusCode::BAD_REQUEST, "image"),
    };
    let guid = format!("look-{id}");
    let path = app.file(me.user, &guid, "original");
    tokio::fs::create_dir_all(path.parent().context("folder")?).await?;
    tokio::fs::write(path, &body).await?;
    app.mine(&me, move |db| {
        db.execute(
            "INSERT OR REPLACE INTO files(guid,mime,size,sticker,have) VALUES(?1,?2,?3,0,1)",
            params![guid, mime, body.len() as i64],
        )?;
        Ok(db.execute("INSERT OR REPLACE INTO looks VALUES(?1,'photo')", [id])?)
    })
    .await?;
    Ok(Json(json!({"ok": true})))
}

async fn portrait(State(app): Shared, Extension(me): Extension<Me>, Param(id): Param<String>) -> Reply<Response> {
    let photo: Option<Vec<u8>> = app
        .mine(&me, move |db| {
            Ok(db.query_row("SELECT photo FROM contacts WHERE id=?1", [id], |r| r.get(0)).unwrap_or(None))
        })
        .await?;
    match photo {
        Some(p) => Ok(([(header::CONTENT_TYPE, "image/jpeg"), (header::CACHE_CONTROL, "private, max-age=3600")], p).into_response()),
        None => no(StatusCode::NOT_FOUND, "photo"),
    }
}

/// Only these types are shown in the page. Anything else is a download: a file someone sent must never run here.
fn shown(mime: &str) -> bool {
    matches!(
        mime,
        "image/jpeg"
            | "image/png"
            | "image/gif"
            | "image/webp"
            | "image/heic"
            | "image/heif"
            | "image/avif"
            | "image/tiff"
            | "video/quicktime"
            | "video/mp4"
            | "video/3gpp"
            | "video/x-m4v"
            | "audio/mp4"
            | "audio/x-m4a"
            | "audio/mpeg"
            | "audio/x-caf"
            | "audio/amr"
            | "audio/x-wav"
            | "audio/wav"
    )
}

async fn file(State(app): Shared, Extension(me): Extension<Me>, Param((guid, kind)): Param<(String, String)>, req: Request) -> Reply<Response> {
    if !sync::is_guid(&guid) || !["original", "preview"].contains(&kind.as_str()) {
        return no(StatusCode::NOT_FOUND, "file");
    }
    let id = guid.clone();
    let row: Option<(Option<String>, Option<String>, Option<String>)> = app
        .mine(&me, move |db| {
            Ok(db
                .query_row("SELECT name,mime,preview FROM files WHERE guid=?1", [id], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })
                .ok())
        })
        .await?;
    let Some((name, mime, preview)) = row else {
        return no(StatusCode::NOT_FOUND, "file");
    };
    let mime = if kind == "preview" { preview } else { mime }.unwrap_or_else(|| "application/octet-stream".into());
    let path = app.file(me.user, &guid, &kind);
    if !path.exists() {
        return no(StatusCode::NOT_FOUND, "file");
    }
    let mut res = tower_http::services::ServeFile::new(path).oneshot(req).await?.map(Body::new);
    let safe = shown(&mime);
    let h = res.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(if safe { &mime } else { "application/octet-stream" })?,
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=86400"));
    let name: String = name
        .unwrap_or_default()
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b".-_".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    h.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_str(&format!("{}; filename*=UTF-8''{name}", if safe { "inline" } else { "attachment" }))?,
    );
    Ok(res.into_response())
}

// --- pairing

async fn pairing(State(app): Shared, Extension(me): Extension<Me>) -> Reply {
    let code = auth::code();
    let mut all = app.pairing.lock().unwrap();
    all.retain(|_, (user, end)| *user != me.user && *end > now());
    all.insert(code.clone(), (me.user, now() + 600));
    Ok(Json(json!({"code": format!("{}-{}", &code[..4], &code[4..]), "seconds": 600})))
}

#[derive(Deserialize)]
struct Pair {
    code: String,
    name: String,
}
/// The Mac goes to the account that showed the code.
async fn pair(State(app): Shared, Json(p): Json<Pair>) -> Reply {
    if app.blocked("\0") {
        return no(StatusCode::TOO_MANY_REQUESTS, "wait");
    }
    let found = app.pairing.lock().unwrap().remove(&auth::clean_code(&p.code)).filter(|(_, end)| *end > now());
    app.failed("\0", found.is_none());
    let Some((user, _)) = found else { return no(StatusCode::FORBIDDEN, "code") };
    let (token, name) = (auth::token(), p.name.chars().filter(|c| !c.is_control()).take(80).collect::<String>());
    let (hash, label) = (auth::digest(&token), name.clone());
    let owner = app
        .with(move |db| {
            db.execute(
                "INSERT INTO devices(hash,user,name,created,seen,sent) VALUES(?1,?2,?3,?4,?4,?4)",
                params![hash, user, label, now()],
            )?;
            accounts::by_id(db, user)
        })
        .await?;
    if let Some(u) = owner {
        app.write(u.email, u.lang, mail::Letter::Mac(name)).await?;
    }
    Ok(Json(json!({"token": token})))
}

/// Its messages stay. Only the link with the Mac is cut.
async fn unpair(State(app): Shared, Extension(me): Extension<Me>, Param(id): Param<String>) -> Reply {
    if id.len() != 16 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return no(StatusCode::BAD_REQUEST, "device");
    }
    let (user, device) = (me.user, id.clone());
    if app
        .with(move |db| Ok(db.execute("DELETE FROM devices WHERE user=?1 AND substr(hash,1,16)=?2", params![user, device])?))
        .await?
        > 0
    {
        let gone = Me { device: id.clone(), ..me };
        app.mine(&gone, move |db| Ok(db.execute("DELETE FROM present WHERE device=?1", [id])?)).await?;
        let _ = tokio::fs::remove_file(app.copy(&gone).0).await;
    }
    Ok(Json(json!({"ok": true})))
}

// --- what the Mac sends

async fn manifest(State(app): Shared, Extension(me): Extension<Me>, Json(m): Json<sync::Manifest>) -> Reply {
    if m.check().is_err() {
        return no(StatusCode::BAD_REQUEST, "manifest");
    }
    let (current, inbox) = app.copy(&me);
    tokio::fs::create_dir_all(&inbox).await?;
    let missing = tokio::task::spawn_blocking(move || m.missing(&current, &inbox).into_iter().cloned().collect::<Vec<_>>()).await?;
    Ok(Json(json!({"missing": missing})))
}

async fn block(State(app): Shared, Extension(me): Extension<Me>, Param(hash): Param<String>, body: axum::body::Bytes) -> Reply {
    use sha2::Digest;
    if !sync::is_hash(&hash) || body.len() > sync::BLOCK || auth::hex(&sha2::Sha256::digest(&body)) != hash {
        return no(StatusCode::BAD_REQUEST, "block");
    }
    let inbox = app.home(me.user).join("inbox");
    tokio::fs::write(inbox.join(format!("{hash}.part")), &body).await?;
    tokio::fs::rename(inbox.join(format!("{hash}.part")), inbox.join(hash)).await?;
    Ok(Json(json!({"ok": true})))
}

async fn commit(State(app): Shared, Extension(me): Extension<Me>, Json(m): Json<sync::Manifest>) -> Reply {
    if m.check().is_err() {
        return no(StatusCode::BAD_REQUEST, "manifest");
    }
    let _one = app.importing.lock().await;
    let ((current, inbox), device) = (app.copy(&me), me.device.clone());
    let report = app
        .mine(&me, move |db| {
            let new = m.assemble(&current, &inbox)?;
            let report = import::run(&new, db, &device, now()).context("import")?;
            std::fs::rename(&new, &current)?;
            for end in ["new-wal", "new-shm"] {
                let _ = std::fs::remove_file(current.with_extension(end));
            }
            for f in std::fs::read_dir(&inbox)?.flatten() {
                let _ = std::fs::remove_file(f.path());
            }
            Ok(report)
        })
        .await?;
    println!(
        "import: {} messages, {} new, {} deleted{}",
        report.messages,
        report.added,
        report.deleted,
        if report.suspicious { ", too many missing: nothing marked" } else { "" }
    );
    app.changed(me.user);
    if !report.fresh.is_empty() {
        let (app, fresh) = (app.clone(), report.fresh.clone());
        tokio::spawn(async move {
            if let Err(e) = notify(app, me, fresh).await {
                eprintln!("notification: {}", e.1);
            }
        });
    }
    Ok(Json(json!(report)))
}

/// Files we still want. The Mac checks by itself that each path is inside its Messages folder.
/// It asks once its messages and contacts are in: the right moment to note that all is well.
async fn wanted(State(app): Shared, Extension(me): Extension<Me>) -> Reply {
    let mac = me.clone();
    app.with(move |db| accounts::sent(db, &mac, now())).await?;
    Ok(Json(
        app.mine(&me, |db| {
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
async fn receive(State(app): Shared, Extension(me): Extension<Me>, Param((guid, kind)): Param<(String, String)>, headers: HeaderMap, body: Body) -> Reply {
    if !sync::is_guid(&guid) || !["original", "preview"].contains(&kind.as_str()) {
        return no(StatusCode::BAD_REQUEST, "file");
    }
    let text = |k: &str| headers.get(k).and_then(|v| v.to_str().ok()).map(String::from);
    let length: Option<u64> = text("content-length").and_then(|v| v.parse().ok());
    let path = app.file(me.user, &guid, &kind);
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
    let (w, h, seconds, bars) = (
        number("x-width"),
        number("x-height"),
        number("x-seconds"),
        text("x-bars").filter(|b| b.len() < 400),
    );
    let mime = text("content-type").filter(|m| shown(m));
    let whole = kind == "original";
    app.mine(&me, move |db| {
        let n = db.execute(
            "UPDATE files SET width=coalesce(?2,width),height=coalesce(?3,height),seconds=coalesce(?4,seconds),bars=coalesce(?5,bars),
             preview=CASE WHEN ?6 THEN ?7 ELSE preview END, mime=CASE WHEN ?6 THEN mime ELSE coalesce(mime,?7) END,
             have=CASE WHEN ?6 THEN have ELSE 1 END, size=CASE WHEN ?6 THEN size ELSE ?8 END WHERE guid=?1",
            params![
                guid,
                w.map(|v| v as i64),
                h.map(|v| v as i64),
                seconds,
                bars,
                kind == "preview",
                mime,
                size as i64
            ],
        )?;
        if n == 1 && kind == "original" {
            store::bump(db)?;
        }
        Ok(())
    })
    .await?;
    if whole {
        app.changed(me.user);
    }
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
async fn contacts(State(app): Shared, Extension(me): Extension<Me>, Json(people): Json<Vec<Person>>) -> Reply {
    use argon2::password_hash::Encoding;
    let n = people.len();
    let (id, device) = (me.user, me.device.clone());
    // other Macs of this account keep theirs; those that were removed do not
    let macs: Vec<String> = app
        .with(move |db| {
            Ok(db
                .prepare("SELECT substr(hash,1,16) FROM devices WHERE user=?1")?
                .query_map([id], |r| r.get(0))?
                .collect::<Result<_, _>>()?)
        })
        .await?;
    let others = macs.into_iter().filter(|m| *m != device).collect::<Vec<_>>();
    app.mine(&me, move |db| {
        let tx = db.transaction()?;
        tx.execute(
            "DELETE FROM contacts WHERE device IS NULL OR device NOT IN (SELECT value FROM json_each(?1))",
            [serde_json::to_string(&others)?],
        )?;
        for p in &people {
            let photo = p.photo.as_deref().map(|b| b.trim_end_matches('=')).and_then(|b| {
                let mut buf = vec![0; b.len()];
                Some(Encoding::B64.decode(b, &mut buf).ok()?.to_vec()).filter(|d| d.starts_with(&[0xFF, 0xD8]))
            });
            tx.execute(
                "INSERT OR REPLACE INTO contacts VALUES(?1,?2,?3,?4,?5,?6,?7)",
                params![
                    &auth::digest(&format!("{device} {}", p.id))[..24],
                    p.name,
                    serde_json::to_string(&p.phones)?,
                    serde_json::to_string(&p.emails)?,
                    p.birthday,
                    photo,
                    device
                ],
            )?;
        }
        store::bump(&tx)?;
        Ok(tx.commit()?)
    })
    .await?;
    app.changed(id);
    println!("contacts: {n}");
    Ok(Json(json!({"contacts": n})))
}

// --- Macs gone silent

/// Looks every hour. The first look waits too: after a stop of the server, Macs need a moment to come back.
async fn watch(app: Arc<App>) {
    let pause = std::time::Duration::from_secs(if cfg!(debug_assertions) { 2 } else { 3600 });
    loop {
        tokio::time::sleep(pause).await;
        if let Err(e) = warn(&app).await {
            eprintln!("watch: {}", e.1);
        }
    }
}
async fn warn(app: &App) -> Result<(), Fail> {
    let Some(mail) = app.mail().await? else { return Ok(()) };
    for s in app.with(|db| accounts::silent(db, now())).await? {
        match mail.send(&s.email, &s.lang, &mail::Letter::Silent(s.name, s.days)).await {
            Ok(()) => app.with(move |db| accounts::warned(db, &s.hash)).await?,
            Err(e) => eprintln!("mail: {e:#}"),
        }
    }
    Ok(())
}

// --- the page

macro_rules! web {
    ($($name:literal: $mime:literal),*) => { &[$(($name, $mime, include_bytes!(concat!("../../web/", $name)))),*] };
}
const WEB: &[(&str, &str, &[u8])] = web!("style.css": "text/css", "langues.js": "text/javascript", "fond.js": "text/javascript", "effets.js": "text/javascript",
    "serveur.js": "text/javascript", "recherche.js": "text/javascript", "papier.js": "text/javascript", "touche.js": "text/javascript", "app.js": "text/javascript", "sw.js": "text/javascript",
    "manifest.webmanifest": "application/manifest+json", "icon.svg": "image/svg+xml", "icon-180.png": "image/png", "icon-192.png": "image/png", "icon-512.png": "image/png",
    "inter.woff2": "font/woff2");

/// Changes with the page. Part of each address, so that browsers may keep the files for good.
fn edition() -> &'static str {
    use sha2::Digest;
    static EDITION: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    EDITION.get_or_init(|| {
        let mut all = sha2::Sha256::new();
        all.update(include_str!("../../web/index.html"));
        WEB.iter().for_each(|f| all.update(f.2));
        auth::hex(&all.finalize())[..12].into()
    })
}

async fn page(req: Request) -> Response {
    let (path, kept) = (req.uri().path().trim_start_matches('/'), req.uri().query().is_some_and(|q| q.starts_with("v=")));
    let cache = |v: &'static str| (header::CACHE_CONTROL, v);
    if path.is_empty() {
        let html = include_str!("../../web/index.html")
            .replacen("<html", "<html data-live", 1)
            .replace(".js\"", &format!(".js?v={}\"", edition()))
            .replace("style.css\"", &format!("style.css?v={}\"", edition()));
        return ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], html).into_response();
    }
    let how = cache(if kept {
        "max-age=31536000, immutable"
    } else if path.ends_with(".js") || path.ends_with(".css") {
        "no-cache"
    } else {
        "max-age=604800"
    });
    let text = |body: String| ([(header::CONTENT_TYPE, "text/javascript"), how.clone()], body).into_response();
    match (path, WEB.iter().find(|f| f.0 == path)) {
        // the invented conversations stay out of the real site
        ("data.js", _) => text("const C=[];".into()),
        ("sw.js", Some(f)) => text(String::from_utf8_lossy(f.2).replacen("EDITION", edition(), 1)),
        (_, Some((_, mime, body))) => ([(header::CONTENT_TYPE, *mime), how], *body).into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

fn address() -> String {
    std::env::var("IMWASSAGE_LISTEN").unwrap_or_else(|_| "0.0.0.0:8080".into())
}

/// Asks the server running here whether it answers. For containers, which have no other tool.
fn health() -> anyhow::Result<()> {
    use std::io::{Read, Write};
    let (wait, port) = (
        std::time::Duration::from_secs(4),
        address().rsplit(':').next().unwrap_or_default().parse::<u16>().context("port")?,
    );
    let mut s = std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), wait)?;
    s.set_read_timeout(Some(wait))?;
    s.write_all(b"GET /api/hello HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
    let mut answer = String::new();
    s.read_to_string(&mut answer)?;
    anyhow::ensure!(answer.starts_with("HTTP/1.1 200"), "no answer");
    Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    match std::env::args().nth(1).as_deref() {
        Some("version" | "--version" | "-V") => {
            println!("iMwassage {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Some("health") => return health(),
        _ => {}
    }
    let dir = PathBuf::from(std::env::var("IMWASSAGE_DATA").unwrap_or_else(|_| "data".into()));
    std::fs::create_dir_all(&dir)?;
    let mut db = accounts::open(&dir.join("accounts.db"))?;
    accounts::migrate(&dir, &mut db, now())?;
    let show = |code: &str| println!("setup code: {}-{}", &code[..4], &code[4..]);
    match std::env::args().nth(1).as_deref() {
        // forgotten password: a code to choose a new one
        Some("reset") => {
            let who = std::env::args().nth(2).unwrap_or_default();
            let Some(u) = accounts::find(&db, &who)? else {
                anyhow::bail!("which account? use: imwassage reset <name>")
            };
            let code = auth::code();
            accounts::ticket(&db, &code, Some(u.id), None, now() + 3600)?;
            println!(
                "open your page with this at the end of the address, within the hour: /#ticket={}-{}",
                &code[..4],
                &code[4..]
            );
            return Ok(());
        }
        // the server must be stopped
        Some("restore") => {
            let (Some(from), Some(who)) = (std::env::args().nth(2), std::env::args().nth(3)) else {
                anyhow::bail!("use: imwassage restore <file> <name>")
            };
            let Some(u) = accounts::find(&db, &who)? else {
                anyhow::bail!("no account with this name")
            };
            let password = match std::env::var("IMWASSAGE_PASSWORD") {
                Ok(p) => p,
                Err(_) => rpassword::prompt_password("password of the backup: ")?,
            };
            let old = backup::restore(std::path::Path::new(&from), &accounts::folder(&dir, u.id), &password, now())?;
            println!("done: the messages are back in the account {}", u.name);
            if let Some(old) = old {
                println!("what it held before is in {}: delete it when all is well", old.display());
            }
            return Ok(());
        }
        Some(other) if other != "serve" => anyhow::bail!("unknown command {other}: use serve, reset, restore, health or version"),
        _ => {}
    }
    if accounts::count(&db)? == 0 {
        let code = auth::code();
        db.execute("DELETE FROM tickets", [])?;
        accounts::ticket(&db, &code, None, None, now() + 30 * 86400)?;
        show(&code);
    }
    let (stop, stopping) = tokio::sync::watch::channel(false);
    let app = Arc::new(App {
        dir,
        accounts: Arc::new(Mutex::new(db)),
        archives: Mutex::default(),
        pairing: Mutex::default(),
        failures: Mutex::default(),
        trips: Mutex::default(),
        importing: tokio::sync::Mutex::new(()),
        live: tokio::sync::broadcast::channel(64).0,
        stopping,
        backups: Mutex::default(),
    });
    let manage = Router::new()
        .route("/api/admin/people", get(people))
        .route("/api/admin/people/{id}", axum::routing::delete(remove))
        .route("/api/admin/people/{id}/reset", post(reset))
        .route("/api/admin/invite", post(invite))
        .route("/api/admin/mail", get(mail_get).post(mail_set))
        .route("/api/admin/sso", get(sso_get).post(sso_set))
        .route_layer(middleware::from_fn(admin));
    let read = Router::new()
        .merge(manage)
        .route("/api/account", post(account))
        .route("/api/status", get(status))
        .route("/api/options", post(options))
        .route("/api/conversations", get(conversations))
        .route("/api/conversations/{id}", get(messages))
        .route("/api/conversations/{id}/look", post(look))
        .route("/api/conversations/{id}/photo", put(look_photo).layer(DefaultBodyLimit::max(20 * 1024 * 1024)))
        .route("/api/search", get(search))
        .route("/api/people", get(writers))
        .route("/api/live", get(live))
        .route("/api/push", get(push_key).post(push_on).delete(push_off))
        .route("/api/backup", get(backup_size).post(backup_ask))
        .route("/api/backup/{token}", get(backup_get))
        .route("/api/portraits/{id}", get(portrait))
        .route("/api/files/{guid}/{kind}", get(file))
        .route("/api/pairing", post(pairing))
        .route("/api/devices/{id}", axum::routing::delete(unpair))
        .route_layer(middleware::from_fn_with_state(app.clone(), browser));
    let write = Router::new()
        .route("/api/sync/app", get(mac_update))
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
        .route("/app", get(mac_app))
        .route("/sso", get(sso_leave))
        .route("/sso/callback", get(sso_return))
        .route("/api/ticket", post(ticket))
        .route("/api/join", post(join))
        .route("/api/forgot", post(forgot))
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/pair", post(pair))
        .merge(read)
        .merge(write)
        .fallback(page)
        .layer(middleware::from_fn(armour))
        .layer(tower_http::compression::CompressionLayer::new())
        .with_state(app.clone());
    tokio::spawn(watch(app));
    let address = address();
    println!("listening on {address}");
    axum::serve(tokio::net::TcpListener::bind(&address).await?, router)
        .with_graceful_shutdown(async move {
            let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("signal");
            tokio::select! { _ = term.recv() => {}, _ = tokio::signal::ctrl_c() => {} }
            let _ = stop.send(true);
        })
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_app_has_a_version() {
        let v: Vec<u32> = super::mac_version().split('.').map(|n| n.parse().unwrap()).collect();
        assert_eq!(v.len(), 3);
    }
    #[test]
    fn days() {
        for (t, d) in [
            (0, "1970-01-01"),
            (951782400, "2000-02-29"),
            (1798761600, "2027-01-01"),
            (1798761599, "2026-12-31"),
        ] {
            assert_eq!(super::day_of(t), d);
        }
    }
}
