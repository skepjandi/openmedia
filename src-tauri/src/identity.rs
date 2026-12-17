//! Identities: the name, address and phone number a person fills into forms. They are sealed the
//! way the passwords vault is, with the same key and their own file and magic bytes, so a vault
//! file can never be read as identities or the other way round.

use std::{path::PathBuf, sync::Mutex};

use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{Error, Result};
use crate::secrets::SecretStore;
use crate::vault::Place;

const MAGIC: &[u8; 4] = b"OMI1";

/// One saved identity. Card numbers and passwords are never part of it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Identity {
    pub id: Uuid,
    pub label: String,
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub phone: String,
    pub company: String,
    pub address1: String,
    pub address2: String,
    pub city: String,
    pub region: String,
    pub postal: String,
    pub country: String,
}

/// What a form field asks for. The page script reports one of these per field; the value comes
/// from the identity in Rust, so the page never receives the rest of the identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    FirstName,
    LastName,
    Name,
    Email,
    Phone,
    Company,
    Address1,
    Address2,
    City,
    Region,
    Postal,
    Country,
}

impl Identity {
    /// The text a field of `kind` receives. Empty when the identity has nothing for it.
    pub fn value(&self, kind: Kind) -> String {
        let text = match kind {
            Kind::Name => {
                return [self.first_name.trim(), self.last_name.trim()]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
            }
            Kind::FirstName => &self.first_name,
            Kind::LastName => &self.last_name,
            Kind::Email => &self.email,
            Kind::Phone => &self.phone,
            Kind::Company => &self.company,
            Kind::Address1 => &self.address1,
            Kind::Address2 => &self.address2,
            Kind::City => &self.city,
            Kind::Region => &self.region,
            Kind::Postal => &self.postal,
            Kind::Country => &self.country,
        };
        text.trim().to_owned()
    }
}

/// The saved identities of one profile. Every read-modify-write holds the place's lock.
pub struct Identities {
    place: Mutex<Place>,
}

impl Identities {
    pub fn new(path: PathBuf, key_id: Uuid) -> Self {
        Self {
            place: Mutex::new(Place { path, key_id }),
        }
    }

    /// Takes over `other`'s file and key, as a switch of profile does.
    pub fn adopt(&self, other: Identities) -> Result<()> {
        *self.lock()? = other.place.into_inner().map_err(|_| Error::Poisoned)?;
        Ok(())
    }

    pub fn list(&self, store: &dyn SecretStore) -> Result<Vec<Identity>> {
        let place = self.lock()?;
        let Some(key) = place.key(store, false)? else {
            return Ok(Vec::new());
        };
        let mut identities: Vec<Identity> = place.open(&key, &[MAGIC])?;
        identities.sort_by(|a, b| a.label.cmp(&b.label));
        Ok(identities)
    }

    /// Adds `identity`, or replaces the saved one with the same id.
    pub fn save(&self, store: &dyn SecretStore, identity: Identity) -> Result<()> {
        let place = self.lock()?;
        let Some(key) = place.key(store, true)? else {
            return Err(Error::Vault("the identity key is missing"));
        };
        let mut identities: Vec<Identity> = place.open(&key, &[MAGIC])?;
        match identities.iter_mut().find(|saved| saved.id == identity.id) {
            Some(saved) => *saved = identity,
            None => identities.push(identity),
        }
        place.seal(&key, MAGIC, &identities)
    }

    pub fn delete(&self, store: &dyn SecretStore, id: Uuid) -> Result<()> {
        let place = self.lock()?;
        let Some(key) = place.key(store, false)? else {
            return Err(Error::Vault("no such identity"));
        };
        let mut identities: Vec<Identity> = place.open(&key, &[MAGIC])?;
        let before = identities.len();
        identities.retain(|saved| saved.id != id);
        if identities.len() == before {
            return Err(Error::Vault("no such identity"));
        }
        place.seal(&key, MAGIC, &identities)
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Place>> {
        self.place.lock().map_err(|_| Error::Poisoned)
    }
}

const FIRST_NAMES: [&str; 8] = [
    "Maya", "Daniel", "Priya", "Lucas", "Amara", "Owen", "Sofia", "Kenji",
];
const LAST_NAMES: [&str; 8] = [
    "Carter",
    "Nguyen",
    "Okafor",
    "Brandt",
    "Lindqvist",
    "Moreau",
    "Ramos",
    "Tanaka",
];
const STREETS: [&str; 6] = [
    "Maple Avenue",
    "Harbor Road",
    "Cedar Lane",
    "Elm Street",
    "Ridge Way",
    "Willow Court",
];
/// City, region, postal code and country, each set internally consistent.
const PLACES: [(&str, &str, &str, &str); 4] = [
    ("Portland", "OR", "97201", "United States"),
    ("Leeds", "England", "LS1 4AP", "United Kingdom"),
    ("Toronto", "ON", "M5V 2T6", "Canada"),
    ("Austin", "TX", "78701", "United States"),
];

/// A random persona for a throwaway sign-up. It is never stored: it is shown, filled once and
/// dropped. It uses reserved values only: `example.com` addresses and fictional 555-01xx numbers.
pub fn sample() -> Result<Identity> {
    let mut bytes = [0u8; 8];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| Error::Vault("no randomness for the sample"))?;
    let first = FIRST_NAMES[usize::from(bytes[0]) % FIRST_NAMES.len()];
    let last = LAST_NAMES[usize::from(bytes[1]) % LAST_NAMES.len()];
    let street = STREETS[usize::from(bytes[2]) % STREETS.len()];
    let (city, region, postal, country) = PLACES[usize::from(bytes[3]) % PLACES.len()];
    Ok(Identity {
        id: Uuid::new_v4(),
        label: "Sample (fake)".to_owned(),
        first_name: first.to_owned(),
        last_name: last.to_owned(),
        email: format!(
            "{}.{}{}@example.com",
            first.to_lowercase(),
            last.to_lowercase(),
            bytes[4] % 90 + 10
        ),
        phone: format!("+1 555-01{:02}", bytes[5] % 100),
        company: String::new(),
        address1: format!("{} {}", 100 + u32::from(bytes[6]) % 900, street),
        address2: String::new(),
        city: city.to_owned(),
        region: region.to_owned(),
        postal: postal.to_owned(),
        country: country.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::MemoryStore;

    fn identity(label: &str, email: &str) -> Identity {
        Identity {
            id: Uuid::new_v4(),
            label: label.to_owned(),
            first_name: "Ada".to_owned(),
            last_name: "Lovelace".to_owned(),
            email: email.to_owned(),
            ..Identity::default()
        }
    }

    #[test]
    fn save_then_list_round_trips_and_sorts_by_label() {
        let dir = tempfile::tempdir().unwrap();
        let store = MemoryStore::default();
        let identities = Identities::new(dir.path().join("identities.vault"), Uuid::new_v4());
        identities
            .save(&store, identity("Work", "ada@work.test"))
            .unwrap();
        identities
            .save(&store, identity("Home", "ada@home.test"))
            .unwrap();
        let listed = identities.list(&store).unwrap();
        let labels: Vec<&str> = listed.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, ["Home", "Work"]);
    }

    #[test]
    fn save_replaces_the_identity_with_the_same_id() {
        let dir = tempfile::tempdir().unwrap();
        let store = MemoryStore::default();
        let identities = Identities::new(dir.path().join("identities.vault"), Uuid::new_v4());
        let mut saved = identity("Home", "old@home.test");
        identities.save(&store, saved.clone()).unwrap();
        saved.email = "new@home.test".to_owned();
        identities.save(&store, saved.clone()).unwrap();
        assert_eq!(identities.list(&store).unwrap(), vec![saved]);
    }

    #[test]
    fn the_file_is_sealed_and_holds_no_plain_text() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("identities.vault");
        let store = MemoryStore::default();
        let identities = Identities::new(path.clone(), Uuid::new_v4());
        identities
            .save(&store, identity("Home", "ada@plain.test"))
            .unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert!(bytes.starts_with(MAGIC));
        assert!(!String::from_utf8_lossy(&bytes).contains("ada@plain.test"));
    }

    #[test]
    fn delete_removes_only_the_named_identity_and_rejects_unknown_ids() {
        let dir = tempfile::tempdir().unwrap();
        let store = MemoryStore::default();
        let identities = Identities::new(dir.path().join("identities.vault"), Uuid::new_v4());
        let kept = identity("Work", "ada@work.test");
        let gone = identity("Home", "ada@home.test");
        identities.save(&store, kept.clone()).unwrap();
        identities.save(&store, gone.clone()).unwrap();
        identities.delete(&store, gone.id).unwrap();
        assert_eq!(identities.list(&store).unwrap(), vec![kept]);
        assert!(identities.delete(&store, gone.id).is_err());
    }

    #[test]
    fn value_joins_names_and_trims_fields() {
        let mut ada = identity("Home", "ada@home.test");
        ada.last_name = "  ".to_owned();
        assert_eq!(ada.value(Kind::Name), "Ada");
        ada.last_name = "Lovelace".to_owned();
        ada.company = "  Analytical Engines  ".to_owned();
        assert_eq!(ada.value(Kind::Name), "Ada Lovelace");
        assert_eq!(ada.value(Kind::Company), "Analytical Engines");
        assert_eq!(ada.value(Kind::Address2), "");
    }

    #[test]
    fn sample_is_coherent_and_uses_reserved_values() {
        for _ in 0..32 {
            let persona = sample().unwrap();
            assert_eq!(persona.label, "Sample (fake)");
            assert!(persona.email.ends_with("@example.com"));
            assert!(persona.email.starts_with(&format!(
                "{}.{}",
                persona.first_name.to_lowercase(),
                persona.last_name.to_lowercase()
            )));
            assert!(persona.phone.starts_with("+1 555-01"));
            assert!(!persona.city.is_empty() && !persona.postal.is_empty());
        }
    }
}
