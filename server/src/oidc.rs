//! Single sign-on with any OpenID Connect provider: Pocket ID, Authentik, Keycloak…
use crate::{accounts::Guest, auth};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::{Client, Url, redirect};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{sync::OnceLock, time::Duration};

#[derive(Clone, Serialize, Deserialize)]
pub struct Settings {
    /// What the button says.
    pub name: String,
    pub issuer: String,
    pub client: String,
    #[serde(default)]
    pub secret: String,
    /// Public address of the site, where people come back.
    pub url: String,
    /// Passwords still open the door too.
    pub password: bool,
}

/// Someone on their way to the provider.
pub struct Trip {
    verifier: String,
    nonce: String,
    pub invitation: Option<String>,
    pub link: Option<i64>,
    pub french: bool,
    pub until: i64,
}

#[derive(Deserialize)]
struct Provider {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    userinfo_endpoint: Option<String>,
    #[serde(default)]
    token_endpoint_auth_methods_supported: Vec<String>,
}

pub fn http() -> &'static Client {
    static HTTP: OnceLock<Client> = OnceLock::new();
    HTTP.get_or_init(|| {
        // the same library as for mail, rather than a second one
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        // a redirect could carry the secret elsewhere
        Client::builder()
            .timeout(Duration::from_secs(10))
            .redirect(redirect::Policy::none())
            .build()
            .expect("http client")
    })
}

impl Settings {
    /// Also asks the provider, to be sure that it is there.
    pub async fn check(&mut self) -> Result<()> {
        for s in [&mut self.name, &mut self.client, &mut self.issuer, &mut self.url] {
            *s = s.trim().to_string();
        }
        self.url = self.url.trim_end_matches('/').into();
        ensure!(!self.name.is_empty() && self.name.chars().count() <= 40 && !self.client.is_empty(), "name");
        ensure!(["https", "http"].contains(&Url::parse(&self.url)?.scheme()), "url");
        // people paste the address with or without its end
        self.issuer = self.provider().await?.issuer;
        Ok(())
    }

    fn back(&self) -> String {
        format!("{}/sso/callback", self.url)
    }

    async fn provider(&self) -> Result<Provider> {
        let base = self.issuer.trim_end_matches('/').trim_end_matches("/.well-known/openid-configuration");
        let p: Provider = http()
            .get(format!("{base}/.well-known/openid-configuration"))
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        ensure!(p.issuer.trim_end_matches('/') == base, "the provider calls itself {}", p.issuer);
        Ok(p)
    }

    /// Where to send the browser, and what to remember meanwhile.
    pub async fn start(&self, state: &str, invitation: Option<String>, link: Option<i64>, french: bool, until: i64) -> Result<(String, Trip)> {
        let trip = Trip {
            verifier: auth::token(),
            nonce: auth::token(),
            invitation,
            link,
            french,
            until,
        };
        let mut to = Url::parse(&self.provider().await?.authorization_endpoint)?;
        to.query_pairs_mut()
            .append_pair("response_type", "code")
            .append_pair("client_id", &self.client)
            .append_pair("redirect_uri", &self.back())
            .append_pair("scope", "openid profile email")
            .append_pair("state", state)
            .append_pair("nonce", &trip.nonce)
            .append_pair("code_challenge", &URL_SAFE_NO_PAD.encode(Sha256::digest(&trip.verifier)))
            .append_pair("code_challenge_method", "S256");
        Ok((to.into(), trip))
    }

    /// Trades the code for the identity. The answer comes straight from the provider, so its address vouches for it (OpenID Connect Core, 3.1.3.7).
    pub async fn finish(&self, trip: &Trip, code: &str, now: i64) -> Result<Guest> {
        #[derive(Deserialize)]
        struct Tokens {
            id_token: String,
            access_token: String,
        }
        let p = self.provider().await?;
        let back = self.back();
        let mut form = vec![
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", &back),
            ("code_verifier", &trip.verifier),
        ];
        let mut ask = http().post(&p.token_endpoint);
        if self.secret.is_empty() || p.token_endpoint_auth_methods_supported.iter().any(|m| m == "client_secret_post") {
            form.push(("client_id", &self.client));
            if !self.secret.is_empty() {
                form.push(("client_secret", &self.secret));
            }
        } else {
            let coded = |s: &str| reqwest::Url::parse_with_params("x:", [("", s)]).map(|u| u.query().unwrap_or("").trim_start_matches('=').to_string());
            ask = ask.basic_auth(coded(&self.client)?, Some(coded(&self.secret)?));
        }
        let answer = ask.form(&form).send().await?;
        if !answer.status().is_success() {
            let (status, why) = (answer.status(), answer.json::<Value>().await.unwrap_or_default());
            bail!("the provider answered {status} {}", why["error"].as_str().unwrap_or(""));
        }
        let t: Tokens = answer.json().await?;
        let claims = claims(&t.id_token)?;
        let (sub, mut email, name) = read(&claims, &p.issuer, &self.client, &trip.nonce, now)?;
        // some providers keep the address for this second question; without an answer, a linked person still gets in
        if claims["email"].is_null()
            && let Some(u) = &p.userinfo_endpoint
            && let Ok(answer) = http().get(u).bearer_auth(&t.access_token).send().await
            && let Ok(more) = answer.json::<Value>().await
            && more["sub"] == sub.as_str()
        {
            email = checked_email(&more);
        }
        Ok(Guest {
            key: format!("{} {sub}", p.issuer),
            email,
            name,
        })
    }
}

fn claims(token: &str) -> Result<Value> {
    let middle = token.split('.').nth(1).context("token")?;
    Ok(serde_json::from_slice(&URL_SAFE_NO_PAD.decode(middle.trim_end_matches('='))?)?)
}

fn checked_email(c: &Value) -> Option<String> {
    (c["email_verified"] == true || c["email_verified"] == "true")
        .then(|| c["email"].as_str().map(String::from))
        .flatten()
}

/// Is this token for us, for this trip, and still good?
fn read(c: &Value, issuer: &str, client: &str, nonce: &str, now: i64) -> Result<(String, Option<String>, Option<String>)> {
    let ours = c["aud"] == client || c["aud"].as_array().is_some_and(|a| a.iter().any(|x| x == client));
    ensure!(c["iss"] == issuer, "issuer");
    ensure!(ours && (c["azp"].is_null() || c["azp"] == client), "audience");
    ensure!(c["nonce"] == nonce, "nonce");
    ensure!(c["exp"].as_f64().is_some_and(|e| e as i64 > now - 60), "expired");
    let sub = c["sub"].as_str().filter(|s| !s.is_empty()).context("subject")?;
    let name = ["preferred_username", "name"].iter().find_map(|k| c[*k].as_str()).map(String::from);
    Ok((sub.into(), checked_email(c), name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn tokens_are_checked() {
        let good = json!({"iss": "https://id.example.com", "aud": ["app"], "sub": "1", "nonce": "n", "exp": 1000, "email": "a@example.com", "email_verified": true, "preferred_username": "a"});
        let ok = |c: &Value| read(c, "https://id.example.com", "app", "n", 900);
        assert_eq!(ok(&good).unwrap(), ("1".into(), Some("a@example.com".into()), Some("a".into())));
        for (k, v) in [
            ("iss", json!("https://other.example.com")),
            ("aud", json!("other")),
            ("azp", json!("other")),
            ("nonce", json!("m")),
            ("exp", json!(1)),
            ("sub", json!("")),
        ] {
            let mut bad = good.clone();
            bad[k] = v;
            assert!(ok(&bad).is_err(), "{k}");
        }
        let mut unchecked = good.clone();
        unchecked["email_verified"] = json!(false);
        assert_eq!(ok(&unchecked).unwrap().1, None);
        let token = format!("x.{}.y", URL_SAFE_NO_PAD.encode(good.to_string()));
        assert_eq!(claims(&token).unwrap(), good);
    }
}
