//! Secrets: passwords, tokens and codes.
use anyhow::{Result, anyhow};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use rand::{RngExt, TryRng, rand_core::UnwrapErr, rngs::SysRng};
use sha2::{Digest, Sha256};

pub const SESSION_SECONDS: i64 = 60 * 86400;

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Tokens are long and random, so a plain hash is enough to keep them out of the database.
pub fn digest(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

pub fn token() -> String {
    let mut bytes = [0u8; 32];
    SysRng.try_fill_bytes(&mut bytes).expect("no randomness");
    hex(&bytes)
}

/// Short code to type by hand. No letter or digit that looks like another one.
pub fn code() -> String {
    const SET: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
    let mut rng = UnwrapErr(SysRng);
    (0..8).map(|_| SET[rng.random_range(0..SET.len())] as char).collect()
}

/// What people type: spaces, dashes and lower case do not matter.
pub fn clean_code(code: &str) -> String {
    code.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_uppercase()
}

pub fn hash(password: &str) -> Result<String> {
    let mut salt = [0u8; 16];
    SysRng.try_fill_bytes(&mut salt)?;
    let salt = SaltString::encode_b64(&salt).map_err(|e| anyhow!("{e}"))?;
    Ok(Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| anyhow!("{e}"))?
        .to_string())
}

pub fn check_password(hash: &str, password: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|h| Argon2::default().verify_password(password.as_bytes(), &h).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn codes() {
        let c = code();
        assert_eq!(c.len(), 8);
        assert_eq!(clean_code(&format!("{}-{} ", c[..4].to_lowercase(), &c[4..])), c);
    }
    #[test]
    fn password() {
        let h = hash("correct horse").unwrap();
        assert!(check_password(&h, "correct horse") && !check_password(&h, "wrong") && !check_password("", ""));
    }
}
