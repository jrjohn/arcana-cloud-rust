//! Fingerprint of a token, for storing it.

use sha2::{Digest, Sha256};

/// SHA-256 of `token` in hexadecimal.
///
/// A signed token cannot be guessed, so a fast hash without salt is enough to
/// keep a copy of the database from being usable for signing in.
#[must_use]
pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hash_is_sha256_and_not_the_token() {
        assert_eq!(hash_token("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_ne!(hash_token("abc"), hash_token("abd"));
    }
}
