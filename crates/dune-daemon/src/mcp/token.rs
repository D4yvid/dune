//! Per-session MCP tokens: 32 random bytes in hex. Only the SHA-256 hex is stored.

use std::fmt::Write;

use sha2::{Digest, Sha256};

/// A new token: 64 lowercase hex digits.
pub fn new_token() -> Result<String, getrandom::Error> {
    let mut bytes = [0u8; 32];

    getrandom::fill(&mut bytes)?;

    Ok(hex(&bytes))
}

/// The stored form of a token: lowercase hex SHA-256.
#[must_use]
pub fn token_hash(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_64_hex_digits_and_never_repeats() {
        let (a, b) = (new_token().unwrap(), new_token().unwrap());

        assert_eq!(a.len(), 64);
        assert!(a.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }

    #[test]
    fn the_hash_is_the_sha256_hex() {
        assert_eq!(
            token_hash("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
