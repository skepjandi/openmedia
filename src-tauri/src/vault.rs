//! The password vault: logins brought in from another browser, or typed in, kept encrypted on disk.
//!
//! One file per profile, `passwords.vault`, holds that profile's logins as JSON sealed with
//! AES-256-GCM. Each profile's 256-bit key
//! is random and lives only in the OS secure store (Keychain, Credential Manager, Secret Service,
//! Android Keystore) through [`SecretStore`]; it is read in Rust and never leaves it. A file
//! copied off the device is noise without the key, and the key without the file opens nothing.
//!
//! Nothing here is reachable from a site webview. The shell may list metadata (never a password
//! or a one-time key), add and edit logins, and ask for one password to show on screen, all only
//! inside an unlock window that a device owner check opened (`import_commands`). A fill sends a
//! password to one page, on one tap, after the page's origin was checked against the login's
//! (`fill`).

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};

use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use uuid::Uuid;
use zeroize::{Zeroize, Zeroizing};

use crate::error::{Error, Result};
use crate::library::set_aside;
use crate::secrets::SecretStore;
use crate::totp::Totp;

/// The secret-store id of the first profile's vault key, from before there were profiles. Every
/// other profile's key is kept under that profile's id, so clearing one vault never touches
/// another's key.
pub const KEY_ID: Uuid = Uuid::from_u128(0x6f70_656e_6d65_6469_612d_7661_756c_7431);

const MAGIC: &[u8; 4] = b"OMV2";
/// The first format. Still read, so an existing vault keeps opening; the next write seals it as
/// [`MAGIC`].
const MAGIC_V1: &[u8; 4] = b"OMV1";
const KEY_BYTES: usize = 32;
/// Most logins one vault holds.
pub const MAX_ENTRIES: usize = 20_000;

/// One saved login, with its password.
#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: Uuid,
    /// The registrable domain.
    pub site: String,
    /// `scheme://host[:port]` the login was saved for.
    pub origin: String,
    pub name: String,
    pub username: String,
    pub password: String,
    /// The authenticator key, when the site asked for a second factor.
    #[serde(default)]
    pub totp: Option<Totp>,
}

impl Drop for Entry {
    fn drop(&mut self) {
        self.password.zeroize();
    }
}

/// A login without its password or authenticator key: what the shell may list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    pub id: Uuid,
    pub site: String,
    pub origin: String,
    pub name: String,
    pub username: String,
    pub has_totp: bool,
}

impl From<&Entry> for Meta {
    fn from(entry: &Entry) -> Self {
        Self {
            id: entry.id,
            site: entry.site.clone(),
            origin: entry.origin.clone(),
            name: entry.name.clone(),
            username: entry.username.clone(),
            has_totp: entry.totp.is_some(),
        }
    }
}

/// A login to add; the vault gives it an id.
pub struct NewEntry {
    pub site: String,
    pub origin: String,
    pub name: String,
    pub username: String,
    pub password: Zeroizing<String>,
    pub totp: Option<Totp>,
}

/// What an edit does to a login's authenticator key.
pub enum TotpChange {
    Keep,
    Remove,
    Set(Totp),
}

/// A login's new details. `password: None` keeps the saved one.
pub struct LoginEdit {
    pub site: String,
    pub origin: String,
    pub username: String,
    pub password: Option<Zeroizing<String>>,
    pub totp: TotpChange,
}

pub struct Vault {
    /// Held for every read-modify-write, so two imports never lose each other's logins. A switch
    /// of profile replaces it (`adopt`).
    place: Mutex<Place>,
}

/// Where one profile's vault lives: its file, and the secure-store id of its key.
pub(crate) struct Place {
    pub(crate) path: PathBuf,
    pub(crate) key_id: Uuid,
}

impl Vault {
    pub fn new(path: PathBuf, key_id: Uuid) -> Self {
        Self {
            place: Mutex::new(Place { path, key_id }),
        }
    }

    /// Takes over `other`'s file and key, as a switch of profile does.
    pub fn adopt(&self, other: Vault) -> Result<()> {
        *self.lock()? = other.place.into_inner().map_err(|_| Error::Poisoned)?;
        Ok(())
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Place>> {
        self.place.lock().map_err(|_| Error::Poisoned)
    }
}

impl Place {
    /// The vault key, made on first use. A vault file left without its key is set aside first, so
    /// the new key starts an empty vault. A store that cannot hold the key is an error: the vault
    /// never falls back to a key on disk.
    pub(crate) fn key(&self, store: &dyn SecretStore, create: bool) -> Result<Option<LessSafeKey>> {
        let hex = match store.get(self.key_id)? {
            Some(hex) => hex,
            None if create => {
                if self.path.exists() {
                    set_aside(&self.path)?;
                }
                let mut raw = Zeroizing::new([0u8; KEY_BYTES]);
                SystemRandom::new()
                    .fill(raw.as_mut())
                    .map_err(|_| Error::Vault("no source of randomness"))?;
                let hex =
                    Zeroizing::new(raw.iter().map(|b| format!("{b:02x}")).collect::<String>());
                store.set(self.key_id, &hex)?;
                hex
            }
            None => return Ok(None),
        };
        let bytes = Zeroizing::new(from_hex(&hex).ok_or(Error::Vault("the key is damaged"))?);
        let unbound = UnboundKey::new(&AES_256_GCM, bytes.as_slice())
            .map_err(|_| Error::Vault("the key is damaged"))?;
        Ok(Some(LessSafeKey::new(unbound)))
    }

    fn read(&self, key: &LessSafeKey) -> Result<Vec<Entry>> {
        self.open(key, &[MAGIC, MAGIC_V1])
    }

    fn write(&self, key: &LessSafeKey, entries: &[Entry]) -> Result<()> {
        self.seal(key, MAGIC, entries)
    }

    /// Opens a file sealed under one of `magics`, the format's magic bytes.
    pub(crate) fn open<T: DeserializeOwned>(
        &self,
        key: &LessSafeKey,
        magics: &[&[u8; 4]],
    ) -> Result<Vec<T>> {
        let sealed = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e.into()),
        };
        let Some(magic) = magics
            .iter()
            .copied()
            .find(|magic| sealed.starts_with(*magic))
        else {
            return Err(Error::Vault("the vault file is not one of ours"));
        };
        let header = magic.len() + NONCE_LEN;
        if sealed.len() < header {
            return Err(Error::Vault("the vault file is damaged"));
        }
        let nonce = Nonce::try_assume_unique_for_key(&sealed[magic.len()..header])
            .map_err(|_| Error::Vault("the vault file is damaged"))?;
        let mut body = Zeroizing::new(sealed[header..].to_vec());
        let plain = key
            .open_in_place(nonce, Aad::from(magic), &mut body)
            .map_err(|_| Error::Vault("the vault cannot be opened with this device's key"))?;
        Ok(serde_json::from_slice(plain)?)
    }

    pub(crate) fn seal<T: Serialize>(
        &self,
        key: &LessSafeKey,
        magic: &[u8; 4],
        items: &[T],
    ) -> Result<()> {
        let mut nonce_bytes = [0u8; NONCE_LEN];
        SystemRandom::new()
            .fill(&mut nonce_bytes)
            .map_err(|_| Error::Vault("no source of randomness"))?;
        let mut body = Zeroizing::new(serde_json::to_vec(items)?);
        key.seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce_bytes),
            Aad::from(magic),
            &mut *body,
        )
        .map_err(|_| Error::Vault("the vault could not be sealed"))?;
        let mut file = Vec::with_capacity(magic.len() + NONCE_LEN + body.len());
        file.extend_from_slice(magic);
        file.extend_from_slice(&nonce_bytes);
        file.extend_from_slice(&body);
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        write_private(&self.path, &file)
    }
}

impl Vault {
    /// Adds logins; one for the same origin and username replaces the older one. Returns how many
    /// were added or updated.
    pub fn add_many(&self, store: &dyn SecretStore, new: Vec<NewEntry>) -> Result<usize> {
        let place = self.lock()?;
        let Some(key) = place.key(store, true)? else {
            return Ok(0);
        };
        let mut entries = place.read(&key)?;
        let mut changed = 0;
        for item in new {
            let position = entries
                .iter()
                .position(|entry| entry.origin == item.origin && entry.username == item.username);
            if let Some(at) = position {
                if entries[at].password != *item.password {
                    entries[at].password.zeroize();
                    entries[at].password = item.password.to_string();
                    changed += 1;
                }
            } else if entries.len() < MAX_ENTRIES {
                entries.push(Entry {
                    id: Uuid::new_v4(),
                    site: item.site,
                    origin: item.origin,
                    name: item.name,
                    username: item.username,
                    password: item.password.to_string(),
                    totp: item.totp,
                });
                changed += 1;
            } else {
                break;
            }
        }
        if changed > 0 {
            place.write(&key, &entries)?;
        }
        Ok(changed)
    }

    /// Adds one login the person typed. A login for the same origin and username is refused, so
    /// the person edits that one instead.
    pub fn add_login(&self, store: &dyn SecretStore, item: NewEntry) -> Result<Uuid> {
        let place = self.lock()?;
        let key = place
            .key(store, true)?
            .ok_or(Error::Vault("the vault key is missing"))?;
        let mut entries = place.read(&key)?;
        if entries.len() >= MAX_ENTRIES {
            return Err(Error::Vault("the vault is full"));
        }
        if entries
            .iter()
            .any(|entry| entry.origin == item.origin && entry.username == item.username)
        {
            return Err(Error::LoginForm("login-duplicate"));
        }
        let id = Uuid::new_v4();
        entries.push(Entry {
            id,
            site: item.site,
            origin: item.origin,
            name: item.name,
            username: item.username,
            password: item.password.to_string(),
            totp: item.totp,
        });
        place.write(&key, &entries)?;
        Ok(id)
    }

    /// Changes a saved login. Its origin and username must stay unique among the logins.
    pub fn update_login(&self, store: &dyn SecretStore, id: Uuid, edit: LoginEdit) -> Result<()> {
        let place = self.lock()?;
        let key = place
            .key(store, false)?
            .ok_or(Error::Vault("no such login"))?;
        let mut entries = place.read(&key)?;
        let at = entries
            .iter()
            .position(|entry| entry.id == id)
            .ok_or(Error::Vault("no such login"))?;
        let clash = entries.iter().enumerate().any(|(other, entry)| {
            other != at && entry.origin == edit.origin && entry.username == edit.username
        });
        if clash {
            return Err(Error::LoginForm("login-duplicate"));
        }
        let entry = &mut entries[at];
        entry.site = edit.site;
        entry.origin = edit.origin;
        entry.username = edit.username;
        if let Some(password) = edit.password {
            entry.password.zeroize();
            entry.password = password.to_string();
        }
        match edit.totp {
            TotpChange::Keep => {}
            TotpChange::Remove => entry.totp = None,
            TotpChange::Set(totp) => entry.totp = Some(totp),
        }
        place.write(&key, &entries)
    }

    /// Every login without its password, by site then username.
    pub fn list(&self, store: &dyn SecretStore) -> Result<Vec<Meta>> {
        let place = self.lock()?;
        let Some(key) = place.key(store, false)? else {
            return Ok(Vec::new());
        };
        let mut metas: Vec<Meta> = place.read(&key)?.iter().map(Meta::from).collect();
        metas.sort_by(|a, b| (&a.site, &a.username).cmp(&(&b.site, &b.username)));
        Ok(metas)
    }

    /// How many logins are saved for `site`. Reveals nothing but a number.
    pub fn count_for_site(&self, store: &dyn SecretStore, site: &str) -> Result<usize> {
        Ok(self
            .list(store)?
            .iter()
            .filter(|meta| meta.site == site)
            .count())
    }

    /// One login with its password, for the caller to show or fill.
    pub fn get(&self, store: &dyn SecretStore, id: Uuid) -> Result<Option<Entry>> {
        let place = self.lock()?;
        let Some(key) = place.key(store, false)? else {
            return Ok(None);
        };
        Ok(place.read(&key)?.into_iter().find(|entry| entry.id == id))
    }

    pub fn delete(&self, store: &dyn SecretStore, id: Uuid) -> Result<()> {
        let place = self.lock()?;
        let Some(key) = place.key(store, false)? else {
            return Ok(());
        };
        let mut entries = place.read(&key)?;
        let before = entries.len();
        entries.retain(|entry| entry.id != id);
        if entries.len() != before {
            place.write(&key, &entries)?;
        }
        Ok(())
    }

    /// Forgets every login of this profile: the file and the key.
    pub fn clear(&self, store: &dyn SecretStore) -> Result<()> {
        let place = self.lock()?;
        match fs::remove_file(&place.path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e.into()),
        }
        store.delete(place.key_id)
    }
}

fn from_hex(text: &str) -> Option<[u8; KEY_BYTES]> {
    if text.len() != KEY_BYTES * 2 || !text.is_ascii() {
        return None;
    }
    let mut out = [0u8; KEY_BYTES];
    for (byte, pair) in out.iter_mut().zip(text.as_bytes().chunks(2)) {
        *byte = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(out)
}

/// Writes `bytes` to `path` through a temporary file, readable by the owner only.
fn write_private(path: &Path, bytes: &[u8]) -> Result<()> {
    let temp = path.with_extension("tmp");
    fs::write(&temp, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&temp, fs::Permissions::from_mode(0o600))?;
    }
    fs::rename(&temp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secrets::MemoryStore;

    const TOTP_KEY: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

    fn new_entry(origin: &str, username: &str, password: &str) -> NewEntry {
        NewEntry {
            site: "example.com".into(),
            origin: origin.into(),
            name: "Example".into(),
            username: username.into(),
            password: Zeroizing::new(password.into()),
            totp: None,
        }
    }

    fn vault() -> (tempfile::TempDir, Vault, MemoryStore) {
        let dir = tempfile::tempdir().unwrap();
        let vault = Vault::new(dir.path().join("passwords.vault"), KEY_ID);
        (dir, vault, MemoryStore::default())
    }

    fn seal_as(magic: &[u8; 4], store: &MemoryStore, entries: &serde_json::Value) -> Vec<u8> {
        let hex = store.get(KEY_ID).unwrap().unwrap();
        let raw = from_hex(&hex).unwrap();
        let key = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &raw).unwrap());
        let nonce = [7u8; NONCE_LEN];
        let mut body = serde_json::to_vec(entries).unwrap();
        key.seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(magic),
            &mut body,
        )
        .unwrap();
        [magic.as_slice(), nonce.as_slice(), body.as_slice()].concat()
    }

    #[test]
    fn a_login_round_trips_and_the_file_holds_no_plain_text() {
        let (dir, vault, store) = vault();
        let added = vault
            .add_many(
                &store,
                vec![new_entry(
                    "https://example.com",
                    "someone@mail",
                    "hunter2-pw",
                )],
            )
            .unwrap();
        assert_eq!(added, 1);
        let metas = vault.list(&store).unwrap();
        assert_eq!(metas.len(), 1);
        let entry = vault.get(&store, metas[0].id).unwrap().unwrap();
        assert_eq!(entry.password, "hunter2-pw");
        let raw = fs::read(dir.path().join("passwords.vault")).unwrap();
        // Each is long enough not to turn up by chance among the random bytes.
        for needle in ["hunter2-pw", "example.com", "someone@mail"] {
            assert!(
                !raw.windows(needle.len()).any(|w| w == needle.as_bytes()),
                "{needle}"
            );
        }
    }

    #[test]
    fn the_same_origin_and_user_is_updated_not_duplicated() {
        let (_dir, vault, store) = vault();
        vault
            .add_many(&store, vec![new_entry("https://example.com", "me", "one")])
            .unwrap();
        let changed = vault
            .add_many(&store, vec![new_entry("https://example.com", "me", "two")])
            .unwrap();
        assert_eq!(changed, 1);
        let unchanged = vault
            .add_many(&store, vec![new_entry("https://example.com", "me", "two")])
            .unwrap();
        assert_eq!(unchanged, 0);
        let metas = vault.list(&store).unwrap();
        assert_eq!(metas.len(), 1);
        assert_eq!(
            vault.get(&store, metas[0].id).unwrap().unwrap().password,
            "two"
        );
    }

    #[test]
    fn a_tampered_file_or_another_key_opens_nothing() {
        let (dir, vault, store) = vault();
        vault
            .add_many(&store, vec![new_entry("https://example.com", "me", "pw")])
            .unwrap();
        let path = dir.path().join("passwords.vault");
        let other_store = MemoryStore::default();
        other_store.set(KEY_ID, &"ab".repeat(32)).unwrap();
        assert!(vault.list(&other_store).is_err());
        let mut raw = fs::read(&path).unwrap();
        let last = raw.len() - 1;
        raw[last] ^= 1;
        fs::write(&path, raw).unwrap();
        assert!(vault.list(&store).is_err());
    }

    #[test]
    fn a_vault_with_no_key_is_empty_and_never_makes_one_to_read() {
        let (_dir, vault, store) = vault();
        assert!(vault.list(&store).unwrap().is_empty());
        assert!(store.get(KEY_ID).unwrap().is_none());
    }

    #[test]
    fn a_vault_file_whose_key_is_gone_is_set_aside_before_a_new_login_is_saved() {
        let (dir, vault, store) = vault();
        vault
            .add_many(
                &store,
                vec![new_entry("https://example.com", "me", "old-pw")],
            )
            .unwrap();
        let lost_key = MemoryStore::default();
        let added = vault
            .add_many(
                &lost_key,
                vec![new_entry("https://example.org", "you", "new-pw")],
            )
            .unwrap();
        assert_eq!(added, 1);
        let metas = vault.list(&lost_key).unwrap();
        assert_eq!(metas.len(), 1);
        let entry = vault.get(&lost_key, metas[0].id).unwrap().unwrap();
        assert_eq!(entry.password, "new-pw");
        let kept = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with("passwords.vault.corrupt-"))
            .count();
        assert_eq!(kept, 1);
    }

    #[test]
    fn delete_removes_one_and_clear_removes_the_file_and_the_key() {
        let (dir, vault, store) = vault();
        vault
            .add_many(
                &store,
                vec![
                    new_entry("https://example.com", "a", "1"),
                    new_entry("https://example.com", "b", "2"),
                ],
            )
            .unwrap();
        let first = vault.list(&store).unwrap()[0].id;
        vault.delete(&store, first).unwrap();
        assert_eq!(vault.list(&store).unwrap().len(), 1);
        vault.clear(&store).unwrap();
        assert!(!dir.path().join("passwords.vault").exists());
        assert!(store.get(KEY_ID).unwrap().is_none());
        assert!(vault.list(&store).unwrap().is_empty());
    }

    #[test]
    fn the_listing_shows_no_password_and_counts_by_site() {
        let (_dir, vault, store) = vault();
        vault
            .add_many(
                &store,
                vec![new_entry("https://example.com", "me", "secret-pw")],
            )
            .unwrap();
        let metas = vault.list(&store).unwrap();
        assert!(!serde_json::to_string(&metas).unwrap().contains("secret-pw"));
        assert_eq!(vault.count_for_site(&store, "example.com").unwrap(), 1);
        assert_eq!(vault.count_for_site(&store, "other.org").unwrap(), 0);
    }

    #[test]
    fn each_profiles_vault_has_its_own_file_and_key() {
        let (dir, vault, store) = vault();
        vault
            .add_many(&store, vec![new_entry("https://example.com", "a", "1")])
            .unwrap();
        let other_key = Uuid::new_v4();
        let other = dir.path().join("other").join("passwords.vault");
        vault.adopt(Vault::new(other.clone(), other_key)).unwrap();
        assert!(vault.list(&store).unwrap().is_empty());
        vault
            .add_many(&store, vec![new_entry("https://example.com", "b", "2")])
            .unwrap();
        assert!(other.exists());
        vault.clear(&store).unwrap();
        assert!(store.get(other_key).unwrap().is_none());

        vault
            .adopt(Vault::new(dir.path().join("passwords.vault"), KEY_ID))
            .unwrap();
        assert_eq!(vault.list(&store).unwrap()[0].username, "a");
    }

    #[test]
    fn hex_keys_decode_only_at_the_exact_length() {
        assert!(from_hex(&"0f".repeat(32)).is_some());
        assert!(from_hex(&"0f".repeat(31)).is_none());
        assert!(from_hex(&"zz".repeat(32)).is_none());
    }

    #[test]
    fn a_vault_written_before_the_current_format_still_opens_and_is_resealed_on_write() {
        let (dir, vault, store) = vault();
        vault
            .add_many(&store, vec![new_entry("https://example.com", "a", "1")])
            .unwrap();
        let legacy = serde_json::json!([{
            "id": Uuid::new_v4().to_string(),
            "site": "example.org",
            "origin": "https://example.org",
            "name": "Example",
            "username": "old",
            "password": "old-pw",
        }]);
        let path = dir.path().join("passwords.vault");
        fs::write(&path, seal_as(MAGIC_V1, &store, &legacy)).unwrap();

        let metas = vault.list(&store).unwrap();
        assert_eq!(metas.len(), 1);
        assert!(!metas[0].has_totp);
        let entry = vault.get(&store, metas[0].id).unwrap().unwrap();
        assert_eq!(entry.password, "old-pw");

        vault
            .add_many(&store, vec![new_entry("https://example.com", "b", "2")])
            .unwrap();
        assert!(fs::read(&path).unwrap().starts_with(MAGIC));
        assert_eq!(vault.list(&store).unwrap().len(), 2);
    }

    #[test]
    fn a_changed_file_magic_does_not_open() {
        let (dir, vault, store) = vault();
        vault
            .add_many(&store, vec![new_entry("https://example.com", "me", "pw")])
            .unwrap();
        let path = dir.path().join("passwords.vault");
        let mut raw = fs::read(&path).unwrap();
        raw[..MAGIC_V1.len()].copy_from_slice(MAGIC_V1);
        fs::write(&path, raw).unwrap();
        assert!(vault.list(&store).is_err());
    }

    #[test]
    fn a_manual_login_is_refused_when_one_for_the_same_origin_and_user_exists() {
        let (_dir, vault, store) = vault();
        vault
            .add_login(&store, new_entry("https://example.com", "me", "one"))
            .unwrap();
        let again = vault.add_login(&store, new_entry("https://example.com", "me", "two"));
        assert!(matches!(again, Err(Error::LoginForm("login-duplicate"))));
        assert_eq!(vault.list(&store).unwrap().len(), 1);
    }

    #[test]
    fn a_one_time_key_stays_out_of_the_listing_and_reads_back_from_the_login() {
        let (_dir, vault, store) = vault();
        let mut item = new_entry("https://example.com", "me", "pw");
        item.totp = Some(crate::totp::parse(TOTP_KEY).unwrap());
        vault.add_login(&store, item).unwrap();
        let metas = vault.list(&store).unwrap();
        assert!(metas[0].has_totp);
        assert!(!serde_json::to_string(&metas).unwrap().contains(TOTP_KEY));
        let entry = vault.get(&store, metas[0].id).unwrap().unwrap();
        assert_eq!(
            entry.totp.as_ref().map(|t| t.secret.as_str()),
            Some(TOTP_KEY)
        );
    }

    #[test]
    fn an_edit_keeps_removes_or_sets_the_one_time_key_and_keeps_the_password_unless_given() {
        let (_dir, vault, store) = vault();
        let mut item = new_entry("https://example.com", "me", "pw");
        item.totp = Some(crate::totp::parse(TOTP_KEY).unwrap());
        let id = vault.add_login(&store, item).unwrap();
        let edit = |password: Option<&str>, totp: TotpChange| LoginEdit {
            site: "example.com".into(),
            origin: "https://example.com".into(),
            username: "me".into(),
            password: password.map(|text| Zeroizing::new(text.into())),
            totp,
        };

        vault
            .update_login(&store, id, edit(None, TotpChange::Keep))
            .unwrap();
        let kept = vault.get(&store, id).unwrap().unwrap();
        assert_eq!(kept.password, "pw");
        assert!(kept.totp.is_some());

        vault
            .update_login(&store, id, edit(Some("new-pw"), TotpChange::Remove))
            .unwrap();
        let removed = vault.get(&store, id).unwrap().unwrap();
        assert_eq!(removed.password, "new-pw");
        assert!(removed.totp.is_none());

        vault
            .update_login(
                &store,
                id,
                edit(None, TotpChange::Set(crate::totp::parse(TOTP_KEY).unwrap())),
            )
            .unwrap();
        assert!(vault.get(&store, id).unwrap().unwrap().totp.is_some());
    }

    #[test]
    fn an_edit_cannot_take_the_origin_and_user_of_another_login() {
        let (_dir, vault, store) = vault();
        vault
            .add_login(&store, new_entry("https://example.com", "me", "one"))
            .unwrap();
        let second = vault
            .add_login(&store, new_entry("https://example.org", "me", "two"))
            .unwrap();
        let clash = LoginEdit {
            site: "example.com".into(),
            origin: "https://example.com".into(),
            username: "me".into(),
            password: None,
            totp: TotpChange::Keep,
        };
        assert!(matches!(
            vault.update_login(&store, second, clash),
            Err(Error::LoginForm("login-duplicate"))
        ));
    }
}
