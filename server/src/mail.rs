//! E-mail, when the administrator gave a server: invitations, lost passwords, and a word when a Mac is connected or has gone silent.
use anyhow::{Result, bail};
use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, header::ContentType},
    transport::smtp::{
        authentication::Credentials,
        client::{Tls, TlsParameters},
    },
};
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Clone, Serialize, Deserialize)]
pub struct Settings {
    pub host: String,
    pub port: u16,
    /// tls (usually 465), starttls (usually 587) or none.
    pub security: String,
    #[serde(default)]
    pub user: String,
    #[serde(default)]
    pub password: String,
    pub from: String,
    /// Public address of the site, for the links.
    pub url: String,
}

pub enum Letter {
    Invitation(String),
    Password(String),
    Mac(String),
    /// Name of the Mac, and days without a word.
    Silent(String, i64),
    Test,
}

impl Letter {
    fn text(&self, french: bool, url: &str) -> (&'static str, String) {
        match (self, french) {
            (Self::Invitation(l), true) => (
                "Invitation à iMwassage",
                format!(
                    "Bonjour,\n\nVous êtes invité à créer un compte sur iMwassage, pour relire vos messages dans un navigateur.\n\n{l}\n\nCe lien marche une fois, pendant 7 jours."
                ),
            ),
            (Self::Invitation(l), false) => (
                "Invitation to iMwassage",
                format!(
                    "Hello,\n\nYou are invited to create an account on iMwassage, to read your messages in a browser.\n\n{l}\n\nThis link works once, for 7 days."
                ),
            ),
            (Self::Password(l), true) => (
                "Nouveau mot de passe iMwassage",
                format!(
                    "Bonjour,\n\nPour choisir un nouveau mot de passe :\n\n{l}\n\nCe lien marche une fois, pendant une heure. Si vous n’avez rien demandé, ne faites rien."
                ),
            ),
            (Self::Password(l), false) => (
                "New iMwassage password",
                format!("Hello,\n\nTo choose a new password:\n\n{l}\n\nThis link works once, for one hour. If you did not ask for it, do nothing."),
            ),
            (Self::Mac(n), true) => (
                "Un Mac a été connecté à iMwassage",
                format!(
                    "Bonjour,\n\n« {n} » envoie maintenant ses messages dans votre compte.\n\nSi ce n’est pas vous, retirez-le dans les réglages et changez votre mot de passe :\n{url}"
                ),
            ),
            (Self::Mac(n), false) => (
                "A Mac was connected to iMwassage",
                format!(
                    "Hello,\n\n“{n}” now sends its messages to your account.\n\nIf this was not you, remove it in Settings and change your password:\n{url}"
                ),
            ),
            (Self::Silent(n, d), true) => (
                "Un Mac n’envoie plus ses messages",
                format!(
                    "Bonjour,\n\n« {n} » n’a rien envoyé à iMwassage depuis {d} jours.\n\nS’il est éteint, c’est normal : il reprendra tout seul. Sinon, ouvrez l’app iMwassage sur ce Mac : elle dit ce qui bloque.\n\nVous ne recevrez pas d’autre mail avant son retour.\n{url}"
                ),
            ),
            (Self::Silent(n, d), false) => (
                "A Mac no longer sends its messages",
                format!(
                    "Hello,\n\n“{n}” has sent nothing to iMwassage for {d} days.\n\nIf it is switched off, all is well: it will carry on by itself. If not, open the iMwassage app on that Mac: it says what is wrong.\n\nYou will not get another letter until it is back.\n{url}"
                ),
            ),
            (Self::Test, true) => ("Essai iMwassage", "Le serveur mail fonctionne.".into()),
            (Self::Test, false) => ("iMwassage test", "The mail server works.".into()),
        }
    }
}

impl Settings {
    pub fn check(&mut self) -> Result<()> {
        for s in [&mut self.host, &mut self.user, &mut self.from, &mut self.url] {
            *s = s.trim().trim_end_matches('/').to_string();
        }
        if self.host.is_empty() || self.port == 0 || !["tls", "starttls", "none"].contains(&self.security.as_str()) {
            bail!("server");
        }
        if !(self.url.starts_with("https://") || self.url.starts_with("http://")) {
            bail!("url");
        }
        self.from.parse::<Mailbox>()?;
        Ok(())
    }

    pub async fn send(&self, to: &str, lang: &str, letter: &Letter) -> Result<()> {
        let (subject, body) = letter.text(lang == "fr", &self.url);
        let message = Message::builder()
            .from(self.from.parse()?)
            .to(Mailbox::new(None, to.parse()?))
            .subject(subject)
            .header(ContentType::TEXT_PLAIN)
            .body(body)?;
        let tls = || TlsParameters::new(self.host.clone());
        let mut smtp = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&self.host)
            .port(self.port)
            .timeout(Some(Duration::from_secs(15)))
            .tls(match self.security.as_str() {
                "tls" => Tls::Wrapper(tls()?),
                "starttls" => Tls::Required(tls()?),
                _ => Tls::None,
            });
        if !self.user.is_empty() {
            smtp = smtp.credentials(Credentials::new(self.user.clone(), self.password.clone()));
        }
        smtp.build().send(message).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn settings() -> Settings {
        Settings {
            host: " mail.example.com ".into(),
            port: 465,
            security: "tls".into(),
            user: String::new(),
            password: String::new(),
            from: "iMwassage <app@example.com>".into(),
            url: "https://messages.example.com/".into(),
        }
    }
    #[test]
    fn settings_are_checked() {
        let mut s = settings();
        s.check().unwrap();
        assert_eq!((s.host.as_str(), s.url.as_str()), ("mail.example.com", "https://messages.example.com"));
        assert!(
            Settings {
                from: "nobody".into(),
                ..settings()
            }
            .check()
            .is_err()
        );
        assert!(
            Settings {
                security: "ssl".into(),
                ..settings()
            }
            .check()
            .is_err()
        );
        assert!(
            Settings {
                url: "javascript:1".into(),
                ..settings()
            }
            .check()
            .is_err()
        );
    }
}
