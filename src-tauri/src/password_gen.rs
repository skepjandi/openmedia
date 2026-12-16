//! Random passwords from the system's CSPRNG. Every character is drawn without modulo bias, and
//! the result always holds at least one character from each class that was chosen.

use ring::rand::{SecureRandom, SystemRandom};
use serde::Deserialize;
use zeroize::Zeroizing;

use crate::error::{Error, Result};

const MIN_LENGTH: usize = 8;
const MAX_LENGTH: usize = 128;

const LOWERCASE: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
const UPPERCASE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &[u8] = b"0123456789";
const SYMBOLS: &[u8] = b"!#$%&()*+,-./:;<=>?@[]^_{|}~";

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub length: usize,
    pub lowercase: bool,
    pub uppercase: bool,
    pub digits: bool,
    pub symbols: bool,
}

pub fn generate(options: Options) -> Result<Zeroizing<String>> {
    if !(MIN_LENGTH..=MAX_LENGTH).contains(&options.length) {
        return Err(Error::LoginForm("login-invalid"));
    }
    let classes: Vec<&[u8]> = [
        (options.lowercase, LOWERCASE),
        (options.uppercase, UPPERCASE),
        (options.digits, DIGITS),
        (options.symbols, SYMBOLS),
    ]
    .into_iter()
    .filter_map(|(chosen, set)| chosen.then_some(set))
    .collect();
    if classes.is_empty() {
        return Err(Error::LoginForm("login-invalid"));
    }
    let pool = classes.concat();
    let rng = SystemRandom::new();
    let mut chars = Zeroizing::new(Vec::with_capacity(options.length));
    for set in &classes {
        chars.push(pick(&rng, set)?);
    }
    while chars.len() < options.length {
        chars.push(pick(&rng, &pool)?);
    }
    shuffle(&rng, &mut chars)?;
    Ok(Zeroizing::new(
        chars.iter().map(|&c| char::from(c)).collect(),
    ))
}

fn pick(rng: &SystemRandom, set: &[u8]) -> Result<u8> {
    Ok(set[below(rng, set.len())?])
}

fn shuffle(rng: &SystemRandom, items: &mut [u8]) -> Result<()> {
    for i in (1..items.len()).rev() {
        let j = below(rng, i + 1)?;
        items.swap(i, j);
    }
    Ok(())
}

/// A uniform number in `0..bound`. Draws that would favor the low end are rejected.
fn below(rng: &SystemRandom, bound: usize) -> Result<usize> {
    let bound = u64::try_from(bound).map_err(|_| Error::LoginForm("login-invalid"))?;
    let span = (1u64 << 32) / bound * bound;
    loop {
        let mut buf = [0u8; 4];
        rng.fill(&mut buf)
            .map_err(|_| Error::Vault("no source of randomness"))?;
        let draw = u64::from(u32::from_le_bytes(buf));
        if draw < span {
            return usize::try_from(draw % bound).map_err(|_| Error::LoginForm("login-invalid"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(length: usize) -> Options {
        Options {
            length,
            lowercase: true,
            uppercase: true,
            digits: true,
            symbols: true,
        }
    }

    #[test]
    fn holds_every_chosen_class_and_nothing_else() {
        let only_digits = Options {
            length: 8,
            lowercase: false,
            uppercase: false,
            digits: true,
            symbols: false,
        };
        for _ in 0..50 {
            let text = generate(only_digits).unwrap();
            assert_eq!(text.len(), 8);
            assert!(text.bytes().all(|c| c.is_ascii_digit()));
        }
        for _ in 0..50 {
            let text = generate(options(12)).unwrap();
            assert_eq!(text.chars().count(), 12);
            assert!(text.chars().any(|c| c.is_ascii_lowercase()));
            assert!(text.chars().any(|c| c.is_ascii_uppercase()));
            assert!(text.chars().any(|c| c.is_ascii_digit()));
            assert!(text.bytes().all(|c| LOWERCASE.contains(&c)
                || UPPERCASE.contains(&c)
                || DIGITS.contains(&c)
                || SYMBOLS.contains(&c)));
        }
    }

    #[test]
    fn refuses_lengths_outside_the_range_and_no_class() {
        assert!(generate(options(MIN_LENGTH - 1)).is_err());
        assert!(generate(options(MAX_LENGTH + 1)).is_err());
        let none = Options {
            length: 16,
            lowercase: false,
            uppercase: false,
            digits: false,
            symbols: false,
        };
        assert!(generate(none).is_err());
    }
}
