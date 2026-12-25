//! Owner password hashing and device tokens.
//!
//! Passwords are stored as Argon2id PHC strings. Device tokens are 32 random
//! bytes in base64url; only their SHA-256 (lowercase hex) is stored, and a
//! token is checked by looking up its hash.

use std::fmt::Write;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use argon2::Argon2;
use argon2::password_hash::phc::PasswordHash;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

/// Failures of the authentication primitives.
#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("password hashing failed: {0}")]
    Hash(String),
    #[error("the system random number generator failed: {0}")]
    Random(String),
}

/// Hashes `password` with Argon2id (default parameters, random salt).
pub fn hash_password(password: &str) -> Result<String, AuthError> {
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(|e| AuthError::Hash(e.to_string()))
}

/// Whether `password` matches the stored PHC string. A malformed hash never
/// matches.
#[must_use]
pub fn verify_password(password: &str, phc: &str) -> bool {
    PasswordHash::new(phc).is_ok_and(|hash| {
        Argon2::default()
            .verify_password(password.as_bytes(), &hash)
            .is_ok()
    })
}

/// Runs one Argon2 verification of `password` against a fixed hash and
/// discards the result, so a login without an owner takes as long as one
/// with an owner and its timing does not tell whether an owner exists.
pub fn verify_without_owner(password: &str) {
    if let Some(phc) = no_owner_hash() {
        let _ = verify_password(password, phc);
    }
}

/// Computes the fixed hash of [`verify_without_owner`] ahead of the first
/// login, so that login is not slower than the ones after it.
pub fn prepare_no_owner_hash() {
    let _ = no_owner_hash();
}

/// Whether anything has asked for the fixed hash of
/// [`verify_without_owner`] in this process (for tests: a server whose owner
/// is set at start never needs it).
#[must_use]
pub fn no_owner_hash_started() -> bool {
    NO_OWNER_HASH_STARTED.load(Ordering::Relaxed)
}

static NO_OWNER_HASH_STARTED: AtomicBool = AtomicBool::new(false);

fn no_owner_hash() -> Option<&'static str> {
    static HASH: OnceLock<Option<String>> = OnceLock::new();

    NO_OWNER_HASH_STARTED.store(true, Ordering::Relaxed);
    HASH.get_or_init(|| hash_password("dune: no owner is set").ok())
        .as_deref()
}

/// A new device token: 32 random bytes, base64url without padding.
pub fn generate_token() -> Result<String, AuthError> {
    random_base64::<32>()
}

/// A new daemon run id: 16 random bytes, base64url without padding.
pub fn generate_run_id() -> Result<String, AuthError> {
    random_base64::<16>()
}

/// A new device id: 16 random bytes, base64url without padding.
pub fn generate_device_id() -> Result<String, AuthError> {
    random_base64::<16>()
}

/// The stored form of a token: lowercase hex SHA-256.
#[must_use]
pub fn hash_token(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .fold(String::with_capacity(64), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

fn random_base64<const N: usize>() -> Result<String, AuthError> {
    let mut bytes = [0u8; N];

    getrandom::fill(&mut bytes).map_err(|e| AuthError::Random(e.to_string()))?;

    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_round_trips_and_rejects_others() {
        let hash = hash_password("correct horse").unwrap();

        assert!(hash.starts_with("$argon2id$"));
        assert!(verify_password("correct horse", &hash));
        assert!(!verify_password("wrong", &hash));
        assert!(!verify_password("correct horse", "not a phc string"));
    }

    #[test]
    fn tokens_are_43_char_base64url_and_unique() {
        let a = generate_token().unwrap();
        let b = generate_token().unwrap();

        assert_eq!(a.len(), 43);
        assert_ne!(a, b);
        assert!(
            a.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        );
    }

    #[test]
    fn token_hash_is_lowercase_hex_sha256() {
        assert_eq!(
            hash_token("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
