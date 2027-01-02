//! Notifications on phones and computers, through the service of each browser. What they say is encrypted for that browser
//! alone (RFC 8291): the service in between, Apple, Google or Mozilla, only sees that something passes.
use anyhow::{Context, Result, anyhow, ensure};
use base64::{Engine, prelude::BASE64_URL_SAFE_NO_PAD as B64};
use imessage_database::rusqlite::{Connection, params};
use ring::{
    aead, agreement, hkdf,
    rand::{SecureRandom, SystemRandom},
    signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair},
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{store, view::News};

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS pushes(endpoint TEXT PRIMARY KEY, session TEXT NOT NULL REFERENCES sessions(hash) ON DELETE CASCADE, public TEXT NOT NULL, secret TEXT NOT NULL, lang TEXT NOT NULL);
";

/// What a browser gives when someone turns notifications on.
#[derive(Clone, Deserialize)]
pub struct Target {
    pub endpoint: String,
    pub public: String,
    pub secret: String,
    #[serde(default)]
    pub lang: String,
}

/// The server posts to an address chosen by a browser: only the known services are accepted.
fn allowed(endpoint: &str) -> bool {
    let Ok(u) = reqwest::Url::parse(endpoint) else { return false };
    if cfg!(debug_assertions) && u.host_str() == Some("127.0.0.1") {
        return true;
    }
    let known = ["push.apple.com", "fcm.googleapis.com", "push.services.mozilla.com", "notify.windows.com"];
    u.scheme() == "https"
        && u.port().is_none()
        && u.host_str()
            .is_some_and(|h| known.iter().any(|k| h == *k || h.strip_suffix(k).is_some_and(|r| r.ends_with('.'))))
}

impl Target {
    pub fn check(&self) -> Result<()> {
        ensure!(self.endpoint.len() < 2000 && allowed(&self.endpoint), "unknown service");
        ensure!(B64.decode(&self.public)?.len() == 65 && B64.decode(&self.secret)?.len() == 16, "bad keys");
        Ok(())
    }
}

pub fn save(db: &Connection, session: &str, t: &Target) -> Result<()> {
    db.execute(
        "INSERT OR REPLACE INTO pushes VALUES(?1,?2,?3,?4,?5)",
        params![t.endpoint, session, t.public, t.secret, if t.lang == "fr" { "fr" } else { "en" }],
    )?;
    Ok(())
}

pub fn targets(db: &Connection, user: i64) -> Result<Vec<Target>> {
    Ok(db
        .prepare("SELECT endpoint,public,secret,lang FROM pushes JOIN sessions ON hash=session WHERE user=?1")?
        .query_map([user], |r| {
            Ok(Target {
                endpoint: r.get(0)?,
                public: r.get(1)?,
                secret: r.get(2)?,
                lang: r.get(3)?,
            })
        })?
        .collect::<Result<_, _>>()?)
}

/// The key that says "it is the same server as before". Made once.
pub struct Key(EcdsaKeyPair);
impl Key {
    pub fn load(db: &Connection) -> Result<Self> {
        let rng = SystemRandom::new();
        let bytes = match store::get(db, "push")? {
            Some(k) => B64.decode(k)?,
            None => {
                let new = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).map_err(|_| anyhow!("key"))?;
                store::set(db, "push", &B64.encode(&new))?;
                new.as_ref().to_vec()
            }
        };
        Ok(Self(
            EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &bytes, &rng).map_err(|e| anyhow!("key: {e}"))?,
        ))
    }
    pub fn public(&self) -> String {
        B64.encode(self.0.public_key())
    }
    fn authorization(&self, endpoint: &str, now: i64) -> Result<String> {
        let origin = reqwest::Url::parse(endpoint)?.origin().ascii_serialization();
        let claims = json!({"aud": origin, "exp": now + 12 * 3600, "sub": env!("CARGO_PKG_REPOSITORY")});
        let text = format!("{}.{}", B64.encode(r#"{"typ":"JWT","alg":"ES256"}"#), B64.encode(claims.to_string()));
        let sign = self.0.sign(&SystemRandom::new(), text.as_bytes()).map_err(|_| anyhow!("signature"))?;
        Ok(format!("vapid t={text}.{}, k={}", B64.encode(sign), self.public()))
    }
}

struct Length(usize);
impl hkdf::KeyType for Length {
    fn len(&self) -> usize {
        self.0
    }
}
fn derive(salt: &[u8], secret: &[u8], info: &[u8], n: usize) -> Result<Vec<u8>> {
    let mut out = vec![0; n];
    hkdf::Salt::new(hkdf::HKDF_SHA256, salt)
        .extract(secret)
        .expand(&[info], Length(n))
        .and_then(|k| k.fill(&mut out))
        .map_err(|_| anyhow!("derivation"))?;
    Ok(out)
}

/// One record of `aes128gcm`, readable by this browser only.
fn seal(t: &Target, text: &[u8]) -> Result<Vec<u8>> {
    let (rng, wrong) = (SystemRandom::new(), |_| anyhow!("encryption"));
    let (theirs, secret) = (B64.decode(&t.public)?, B64.decode(&t.secret)?);
    let mine = agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &rng).map_err(wrong)?;
    let public = mine.compute_public_key().map_err(wrong)?;
    let shared = agreement::agree_ephemeral(mine, &agreement::UnparsedPublicKey::new(&agreement::ECDH_P256, &theirs), |s| s.to_vec()).map_err(wrong)?;
    let common = derive(&secret, &shared, &[b"WebPush: info\0", theirs.as_slice(), public.as_ref()].concat(), 32)?;
    let mut salt = [0; 16];
    rng.fill(&mut salt).map_err(wrong)?;
    let key = derive(&salt, &common, b"Content-Encoding: aes128gcm\0", 16)?;
    let nonce = derive(&salt, &common, b"Content-Encoding: nonce\0", 12)?;
    let mut body = [text, &[2]].concat();
    aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_128_GCM, &key).map_err(wrong)?)
        .seal_in_place_append_tag(aead::Nonce::try_assume_unique_for_key(&nonce).map_err(wrong)?, aead::Aad::empty(), &mut body)
        .map_err(wrong)?;
    Ok([&salt[..], &4096u32.to_be_bytes(), &[65], public.as_ref(), &body].concat())
}

/// False when this browser no longer wants anything: it can be forgotten.
pub async fn send(key: &Key, t: &Target, what: &Value, now: i64) -> Result<bool> {
    let answer = crate::oidc::http()
        .post(&t.endpoint)
        .header("authorization", key.authorization(&t.endpoint, now)?)
        .header("content-encoding", "aes128gcm")
        .header("content-type", "application/octet-stream")
        .header("ttl", "86400")
        .header("urgency", "high")
        .body(seal(t, what.to_string().as_bytes())?)
        .send()
        .await
        .context("no answer")?;
    let code = answer.status().as_u16();
    if code == 404 || code == 410 {
        return Ok(false);
    }
    ensure!(answer.status().is_success(), "answered {code}");
    Ok(true)
}

/// A few messages are told one by one, a crowd in one line.
pub fn words(news: &[News], lang: &str) -> Vec<Value> {
    let fr = lang == "fr";
    if news.len() > 4 {
        let n = news.len();
        let text = if fr { format!("{n} nouveaux messages") } else { format!("{n} new messages") };
        return vec![json!({"title": "iMwassage", "body": text, "chat": null})];
    }
    news.iter()
        .map(|n| {
            let text = match (n.text.as_str(), n.kind) {
                ("", "photo") => "Photo",
                ("", "video") => ["Video", "Vidéo"][usize::from(fr)],
                ("", "audio") => ["Voice message", "Message vocal"][usize::from(fr)],
                ("", "poll") => ["Sent a poll", "Sondage"][usize::from(fr)],
                ("", "touch") => ["Digital Touch Message", "Digital Touch"][usize::from(fr)],
                ("", "file") => ["File", "Fichier"][usize::from(fr)],
                ("", _) => "Message",
                (t, _) => t,
            };
            let body = n.who.as_ref().map_or_else(|| text.to_string(), |w| format!("{w}: {text}"));
            json!({"title": n.title, "body": body, "chat": n.thread})
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_known_services() {
        assert!(allowed("https://web.push.apple.com/abc") && allowed("https://fcm.googleapis.com/fcm/send/x"));
        for bad in [
            "http://web.push.apple.com/a",
            "https://evilpush.apple.com.example.com/",
            "https://notpush.apple.com/",
            "https://192.168.1.1/",
            "https://fcm.googleapis.com:8443/",
        ] {
            assert!(!allowed(bad), "{bad}");
        }
    }
}
