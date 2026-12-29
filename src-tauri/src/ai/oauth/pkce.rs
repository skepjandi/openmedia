use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ring::rand::{SecureRandom, SystemRandom};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::error::{Error, Result};

const RANDOM_BYTES: usize = 32;

/// A PKCE verifier (RFC 7636) and its S256 challenge. The verifier never leaves Rust.
pub struct Pkce {
    pub verifier: Zeroizing<String>,
    pub challenge: String,
}

impl Pkce {
    pub fn new() -> Result<Self> {
        let verifier = Zeroizing::new(random_token(RANDOM_BYTES)?);
        Ok(Self {
            challenge: challenge_for(&verifier),
            verifier,
        })
    }
}

/// A URL-safe random string of `bytes` random bytes, encoded without padding.
pub fn random_token(bytes: usize) -> Result<String> {
    let mut buffer = vec![0_u8; bytes];
    SystemRandom::new()
        .fill(&mut buffer)
        .map_err(|_| Error::Connection("could not start the sign-in".to_owned()))?;
    Ok(URL_SAFE_NO_PAD.encode(buffer))
}

pub fn challenge_for(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn challenge_matches_the_rfc_7636_example() {
        assert_eq!(
            challenge_for("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn new_verifier_is_long_enough_and_url_safe() {
        let pkce = Pkce::new().expect("random bytes");
        assert!(pkce.verifier.len() >= 43);
        assert!(
            pkce.verifier
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        );
        assert_eq!(pkce.challenge, challenge_for(&pkce.verifier));
    }

    #[test]
    fn two_attempts_never_share_a_verifier() {
        let first = Pkce::new().expect("random bytes");
        let second = Pkce::new().expect("random bytes");
        assert_ne!(first.verifier, second.verifier);
    }
}
