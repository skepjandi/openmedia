//! One-time codes of RFC 6238 over the HMAC of RFC 4226, for logins whose site asks for a second
//! factor. The shared key is kept sealed in the vault; only the code leaves Rust.

use std::time::{SystemTime, UNIX_EPOCH};

use ring::hmac;
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, Zeroizing};

use crate::error::{Error, Result};

const DEFAULT_DIGITS: u32 = 6;
const DEFAULT_PERIOD: u64 = 30;
const MIN_KEY_BYTES: usize = 10;
const MAX_PERIOD: u64 = 300;
const MAX_INPUT_BYTES: usize = 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Algorithm {
    #[default]
    Sha1,
    Sha256,
    Sha512,
}

/// The authenticator settings of one login. The key is base32, as the site shows it.
#[derive(Clone, Serialize, Deserialize)]
pub struct Totp {
    pub secret: String,
    pub algorithm: Algorithm,
    pub digits: u32,
    pub period: u64,
}

impl Drop for Totp {
    fn drop(&mut self) {
        self.secret.zeroize();
    }
}

/// A code and the seconds until it changes.
#[derive(Debug, Serialize)]
pub struct Code {
    pub code: String,
    pub remaining: u64,
}

/// Reads what the person typed: a base32 setup key, or the `otpauth://totp/` link a site shows as
/// a QR code. A bare key uses the defaults most sites use: SHA-1, six digits, thirty seconds.
pub fn parse(input: &str) -> Result<Totp> {
    let input = input.trim();
    if input.len() > MAX_INPUT_BYTES {
        return Err(invalid());
    }
    let totp = if input
        .get(..8)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("otpauth:"))
    {
        parse_link(input)?
    } else {
        Totp {
            secret: normalize_key(input)?,
            algorithm: Algorithm::Sha1,
            digits: DEFAULT_DIGITS,
            period: DEFAULT_PERIOD,
        }
    };
    check(&totp)?;
    Ok(totp)
}

fn parse_link(input: &str) -> Result<Totp> {
    let url = url::Url::parse(input).map_err(|_| invalid())?;
    if url.scheme() != "otpauth" || url.host_str() != Some("totp") {
        return Err(invalid());
    }
    let mut secret = None;
    let mut algorithm = Algorithm::Sha1;
    let mut digits = DEFAULT_DIGITS;
    let mut period = DEFAULT_PERIOD;
    for (key, value) in url.query_pairs() {
        match key.as_ref() {
            "secret" => secret = Some(Zeroizing::new(value.into_owned())),
            "algorithm" => {
                algorithm = match value.to_ascii_uppercase().as_str() {
                    "SHA1" => Algorithm::Sha1,
                    "SHA256" => Algorithm::Sha256,
                    "SHA512" => Algorithm::Sha512,
                    _ => return Err(invalid()),
                }
            }
            "digits" => digits = value.parse().map_err(|_| invalid())?,
            "period" => period = value.parse().map_err(|_| invalid())?,
            _ => {}
        }
    }
    let secret = secret.ok_or_else(invalid)?;
    Ok(Totp {
        secret: normalize_key(&secret)?,
        algorithm,
        digits,
        period,
    })
}

fn check(totp: &Totp) -> Result<()> {
    if !(6..=8).contains(&totp.digits) || !(1..=MAX_PERIOD).contains(&totp.period) {
        return Err(invalid());
    }
    Ok(())
}

fn normalize_key(text: &str) -> Result<String> {
    let bytes = Zeroizing::new(base32_decode(text).ok_or_else(invalid)?);
    if bytes.len() < MIN_KEY_BYTES {
        return Err(invalid());
    }
    Ok(text
        .chars()
        .filter(|c| !c.is_ascii_whitespace() && *c != '=')
        .map(|c| c.to_ascii_uppercase())
        .collect())
}

/// Seconds since the epoch, with the code for that second.
pub fn code_now(totp: &Totp) -> Result<Code> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Error::Vault("the clock is set before 1970"))?
        .as_secs();
    Ok(Code {
        code: code_at(totp, now)?,
        remaining: totp.period - now % totp.period,
    })
}

fn code_at(totp: &Totp, unix_seconds: u64) -> Result<String> {
    let key = Zeroizing::new(base32_decode(&totp.secret).ok_or_else(invalid)?);
    let algorithm = match totp.algorithm {
        Algorithm::Sha1 => hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY,
        Algorithm::Sha256 => hmac::HMAC_SHA256,
        Algorithm::Sha512 => hmac::HMAC_SHA512,
    };
    let counter = (unix_seconds / totp.period).to_be_bytes();
    let tag = hmac::sign(&hmac::Key::new(algorithm, &key), &counter);
    let digest = tag.as_ref();
    let offset = usize::from(digest[digest.len() - 1] & 0x0f);
    let binary = u32::from_be_bytes([
        digest[offset] & 0x7f,
        digest[offset + 1],
        digest[offset + 2],
        digest[offset + 3],
    ]);
    let modulus = 10u32.pow(totp.digits);
    Ok(format!(
        "{:0width$}",
        binary % modulus,
        width = totp.digits as usize
    ))
}

/// RFC 4648 base32. Case, spaces and `=` padding are optional.
fn base32_decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 5 / 8);
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for byte in text.bytes() {
        if byte.is_ascii_whitespace() || byte == b'=' {
            continue;
        }
        let value = match byte.to_ascii_uppercase() {
            c @ b'A'..=b'Z' => c - b'A',
            c @ b'2'..=b'7' => c - b'2' + 26,
            _ => return None,
        };
        buffer = (buffer << 5) | u32::from(value);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    Some(out)
}

fn invalid() -> Error {
    Error::LoginForm("login-totp")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(algorithm: Algorithm, ascii: &[u8]) -> Totp {
        Totp {
            secret: base32_text(ascii),
            algorithm,
            digits: 8,
            period: 30,
        }
    }

    fn base32_text(bytes: &[u8]) -> String {
        let mut out = String::new();
        let mut buffer = 0u32;
        let mut bits = 0;
        for &byte in bytes {
            buffer = (buffer << 8) | u32::from(byte);
            bits += 8;
            while bits >= 5 {
                bits -= 5;
                out.push(char::from(ALPHABET[((buffer >> bits) & 31) as usize]));
            }
        }
        if bits > 0 {
            out.push(char::from(ALPHABET[((buffer << (5 - bits)) & 31) as usize]));
        }
        out
    }

    const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

    const SHA1_KEY: &[u8] = b"12345678901234567890";
    const SHA256_KEY: &[u8] = b"12345678901234567890123456789012";
    const SHA512_KEY: &[u8] = b"1234567890123456789012345678901234567890123456789012345678901234";

    #[test]
    fn matches_the_rfc_6238_vectors() {
        let vectors: [(u64, [&str; 3]); 6] = [
            (59, ["94287082", "46119246", "90693936"]),
            (1111111109, ["07081804", "68084774", "25091201"]),
            (1111111111, ["14050471", "67062674", "99943326"]),
            (1234567890, ["89005924", "91819424", "93441116"]),
            (2000000000, ["69279037", "90698825", "38618901"]),
            (20000000000, ["65353130", "77737706", "47863826"]),
        ];
        let keys = [
            (Algorithm::Sha1, SHA1_KEY),
            (Algorithm::Sha256, SHA256_KEY),
            (Algorithm::Sha512, SHA512_KEY),
        ];
        for (seconds, codes) in vectors {
            for ((algorithm, ascii), expected) in keys.into_iter().zip(codes) {
                let totp = key(algorithm, ascii);
                assert_eq!(code_at(&totp, seconds).unwrap(), expected);
            }
        }
    }

    #[test]
    fn decodes_the_rfc_4648_vectors() {
        let cases: [(&str, &[u8]); 7] = [
            ("", b""),
            ("MY======", b"f"),
            ("MZXQ====", b"fo"),
            ("MZXW6===", b"foo"),
            ("MZXW6YQ=", b"foob"),
            ("MZXW6YTB", b"fooba"),
            ("MZXW6YTBOI======", b"foobar"),
        ];
        for (text, bytes) in cases {
            assert_eq!(base32_decode(text).unwrap(), bytes);
        }
    }

    #[test]
    fn a_bare_key_uses_the_common_defaults() {
        let totp = parse(&format!("  {} ", base32_text(SHA1_KEY).to_lowercase())).unwrap();
        assert_eq!(totp.algorithm, Algorithm::Sha1);
        assert_eq!((totp.digits, totp.period), (6, 30));
        assert_eq!(totp.secret, base32_text(SHA1_KEY));
    }

    #[test]
    fn an_otpauth_link_sets_its_parameters() {
        let link = format!(
            "otpauth://totp/Example:me?secret={}&algorithm=SHA256&digits=8&period=60",
            base32_text(SHA256_KEY)
        );
        let totp = parse(&link).unwrap();
        assert_eq!(totp.algorithm, Algorithm::Sha256);
        assert_eq!((totp.digits, totp.period), (8, 60));
    }

    #[test]
    fn rejects_keys_and_settings_that_cannot_work() {
        assert!(parse("GEZDGNBV").is_err());
        assert!(parse("not base32!").is_err());
        assert!(parse("otpauth://hotp/x?secret=GEZDGNBVGY3TQOJQ").is_err());
        assert!(
            parse(&format!(
                "otpauth://totp/x?secret={}&digits=5",
                base32_text(SHA1_KEY)
            ))
            .is_err()
        );
        assert!(
            parse(&format!(
                "otpauth://totp/x?secret={}&period=0",
                base32_text(SHA1_KEY)
            ))
            .is_err()
        );
        assert!(
            parse(&format!(
                "otpauth://totp/x?secret={}&algorithm=MD5",
                base32_text(SHA1_KEY)
            ))
            .is_err()
        );
    }

    #[test]
    fn the_code_has_the_requested_width() {
        let totp = Totp {
            secret: base32_text(SHA1_KEY),
            algorithm: Algorithm::Sha1,
            digits: 6,
            period: 30,
        };
        let code = code_at(&totp, 59).unwrap();
        assert_eq!(code.len(), 6);
        assert_eq!(code, "287082");
    }
}
