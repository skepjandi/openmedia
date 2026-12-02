//! Importing straight from a browser installed on this computer: no export, no files to choose.
//! [`detect`] lists the browsers and profiles found; [`read`] reads one profile's bookmarks,
//! history, search engine and, where the OS lets it, saved passwords, into the same pending state
//! the exported files feed (`ImportState`). Desktop only: iOS and the sandboxed stores cannot read
//! another app's folders, so they keep the exported-file path.

mod chromium;
mod crypto;
mod firefox;
mod os_key;
#[cfg(target_os = "macos")]
mod safari;
mod sqlite;

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::Serialize;

use super::{Found, parse::MAX_FILE_BYTES};
use crate::error::{Error, Result};

const FIREFOX: (&str, &str) = ("firefox", "Firefox");
#[cfg(target_os = "macos")]
const SAFARI: (&str, &str) = ("safari", "Safari");

/// The folders browsers keep their data in, resolved from the environment once.
pub struct Roots {
    pub home: PathBuf,
    pub config: PathBuf,
    pub local_app_data: Option<PathBuf>,
    pub app_data: Option<PathBuf>,
}

impl Roots {
    pub fn from_env() -> Option<Self> {
        let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
        let home = var("HOME").or_else(|| var("USERPROFILE"))?;
        Some(Self {
            config: var("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config")),
            local_app_data: var("LOCALAPPDATA"),
            app_data: var("APPDATA"),
            home,
        })
    }
}

impl Roots {
    /// The same folders with the home folder taken from outside the app's sandbox container
    /// (`/Users/me/Library/Containers/<app>/Data` becomes `/Users/me`), so a folder picker can
    /// start where the browser really keeps its data. Without a container it changes nothing.
    pub fn outside_container(mut self) -> Self {
        let real = self
            .home
            .to_str()
            .and_then(|home| home.split_once("/Library/Containers/"))
            .map(|(user, _)| PathBuf::from(user));
        if let Some(real) = real {
            self.config = real.join(".config");
            self.home = real;
        }
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
}

/// A browser found on this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Detected {
    pub id: String,
    pub name: String,
    pub profiles: Vec<Profile>,
}

/// Where a browser keeps its profiles on this system, whether or not it is installed.
pub struct Location {
    pub id: &'static str,
    pub name: &'static str,
    pub path: PathBuf,
}

pub fn locations(roots: &Roots) -> Vec<Location> {
    let mut found: Vec<Location> = chromium::BROWSERS
        .iter()
        .filter_map(|def| {
            Some(Location {
                id: def.id,
                name: def.name,
                path: def.user_data_path(roots)?,
            })
        })
        .collect();
    if let Some(path) = firefox::profile_folders(roots).into_iter().next() {
        found.push(Location {
            id: FIREFOX.0,
            name: FIREFOX.1,
            path,
        });
    }
    #[cfg(target_os = "macos")]
    found.push(Location {
        id: SAFARI.0,
        name: SAFARI.1,
        path: roots.home.join("Library/Safari"),
    });
    found
}

/// A browser the person can import from by choosing its folder, with where that folder is in words
/// they can paste into the picker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FolderChoice {
    pub id: String,
    pub name: String,
    pub hint: String,
}

pub fn folder_choices(roots: &Roots) -> Vec<FolderChoice> {
    locations(roots)
        .into_iter()
        .map(|location| FolderChoice {
            id: location.id.into(),
            name: location.name.into(),
            hint: friendly_path(roots, &location.path),
        })
        .collect()
}

/// A path as people write it: `~/...` under the home folder, `%LOCALAPPDATA%\...` on Windows.
fn friendly_path(roots: &Roots, path: &Path) -> String {
    let under = |base: &Path, name: &str| {
        path.strip_prefix(base)
            .ok()
            .map(|rest| format!("{name}/{}", rest.display()))
    };
    let named = if cfg!(target_os = "windows") {
        roots
            .local_app_data
            .as_deref()
            .and_then(|base| under(base, "%LOCALAPPDATA%"))
            .or_else(|| {
                roots
                    .app_data
                    .as_deref()
                    .and_then(|base| under(base, "%APPDATA%"))
            })
            .map(|text| text.replace('/', "\\"))
    } else {
        under(&roots.home, "~")
    };
    named.unwrap_or_else(|| path.display().to_string())
}

/// The folder the picker opens in for one browser, when the browser is one this app knows.
pub fn start_folder(roots: &Roots, browser: &str) -> Option<PathBuf> {
    locations(roots)
        .into_iter()
        .find(|location| location.id == browser)
        .map(|location| location.path)
}

/// Reads a small text file; `None` when it is absent, unreadable or larger than an import takes.
fn read_text(path: &Path) -> Option<String> {
    let meta = fs::metadata(path).ok()?;
    if usize::try_from(meta.len()).ok()? > MAX_FILE_BYTES {
        return None;
    }
    fs::read_to_string(path).ok()
}

/// The browsers on this computer that have a profile to read, the most used first.
pub fn detect(roots: &Roots) -> Vec<Detected> {
    let mut found: Vec<Detected> = chromium::BROWSERS
        .iter()
        .filter_map(|def| {
            let profiles = chromium::profiles(&def.user_data(roots)?);
            (!profiles.is_empty()).then(|| Detected {
                id: def.id.into(),
                name: def.name.into(),
                profiles,
            })
        })
        .collect();
    let firefox: Vec<Profile> = firefox::profile_folders(roots)
        .iter()
        .flat_map(|folder| firefox::profiles(folder))
        .collect();
    if !firefox.is_empty() {
        found.push(Detected {
            id: FIREFOX.0.into(),
            name: FIREFOX.1.into(),
            profiles: firefox,
        });
    }
    #[cfg(target_os = "macos")]
    if roots.home.join("Library/Safari").is_dir() {
        found.push(Detected {
            id: SAFARI.0.into(),
            name: SAFARI.1.into(),
            profiles: vec![Profile {
                id: "default".into(),
                name: SAFARI.1.into(),
            }],
        });
    }
    found
}

/// Reads one profile of one detected browser. Both ids must be ones [`detect`] lists: nothing the
/// shell sends is used as a path.
pub fn read(roots: &Roots, browser: &str, profile: &str) -> Result<Found> {
    let detected = detect(roots);
    let known = detected
        .iter()
        .find(|entry| entry.id == browser)
        .and_then(|entry| entry.profiles.iter().find(|item| item.id == profile));
    if known.is_none() {
        return Err(Error::Import("that browser was not found".into()));
    }
    if let Some(def) = chromium::BROWSERS.iter().find(|def| def.id == browser) {
        let user_data = def
            .user_data(roots)
            .ok_or_else(|| Error::Import("that browser was not found".into()))?;
        let opener = os_key::OsOpener::new(def, &user_data);
        return chromium::read(&user_data.join(profile), &opener);
    }
    if browser == FIREFOX.0 {
        let folder = firefox::profile_folders(roots)
            .into_iter()
            .map(|folder| folder.join(profile))
            .find(|path| path.join("places.sqlite").is_file())
            .ok_or_else(|| Error::Import("that browser was not found".into()))?;
        return firefox::read(&folder);
    }
    #[cfg(target_os = "macos")]
    if browser == SAFARI.0 {
        return safari::read(&roots.home.join("Library/Safari"));
    }
    Err(Error::Import("that browser was not found".into()))
}

/// Reads one folder the person picked in the system's folder picker: a Chromium user-data folder
/// (every profile in it), a single Chromium profile, a Firefox profile or the folder of profiles,
/// or Safari's folder. This is the route inside the stores' sandboxes, where the picked folder is
/// the only one of another app's folders the system lets this app read. Saved passwords are not
/// read from a folder: the key that opens them lives in a keychain the sandbox does not reach, so
/// Chromium's are counted and the person is pointed at the browser's password export.
///
/// Each profile comes back with a name for it, which `ImportState::add` uses to count one
/// profile once.
pub fn read_folder(folder: &Path) -> Result<Vec<(String, Found)>> {
    let named = |id: &str| format!("{}/{id}", folder.display());
    #[cfg(target_os = "macos")]
    if ["Bookmarks.plist", "History.db"]
        .iter()
        .any(|file| folder.join(file).is_file())
    {
        return Ok(vec![(named("safari"), safari::read(folder)?)]);
    }
    let chromium_profiles = chromium::profiles(folder);
    if !chromium_profiles.is_empty() {
        return chromium_profiles
            .iter()
            .map(|profile| {
                let found = chromium::read(&folder.join(&profile.id), &NoKeys)?;
                Ok((named(&profile.id), found))
            })
            .collect();
    }
    if ["Bookmarks", "History", "Login Data", "Preferences"]
        .iter()
        .any(|file| folder.join(file).is_file())
    {
        return Ok(vec![(named("profile"), chromium::read(folder, &NoKeys)?)]);
    }
    if folder.join("places.sqlite").is_file() {
        return Ok(vec![(named("profile"), firefox::read(folder)?)]);
    }
    let firefox_profiles = firefox::profiles(folder);
    if !firefox_profiles.is_empty() {
        return firefox_profiles
            .iter()
            .map(|profile| {
                Ok((
                    named(&profile.id),
                    firefox::read(&folder.join(&profile.id))?,
                ))
            })
            .collect();
    }
    Err(Error::Import(
        "that folder holds no browser profile; choose the browser's own folder or a profile in it"
            .into(),
    ))
}

/// The opener for a profile whose password key is out of reach: every sealed password is counted
/// as one that could not be read.
struct NoKeys;

impl chromium::Opener for NoKeys {
    fn open(&self, _sealed: &[u8]) -> Option<zeroize::Zeroizing<String>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_browser_or_profile_that_was_not_detected_is_refused() {
        let home = tempfile::tempdir().unwrap();
        let roots = Roots {
            home: home.path().to_path_buf(),
            config: home.path().join(".config"),
            local_app_data: Some(home.path().join("Local")),
            app_data: Some(home.path().join("Roaming")),
        };
        assert!(detect(&roots).is_empty());
        assert!(read(&roots, "chrome", "Default").is_err());
        assert!(read(&roots, "chrome", "../../etc").is_err());
    }

    fn roots_in(home: &Path) -> Roots {
        Roots {
            home: home.to_path_buf(),
            config: home.join(".config"),
            local_app_data: Some(home.join("Local")),
            app_data: Some(home.join("Roaming")),
        }
    }

    fn chromium_profile(path: &Path, url: &str) {
        fs::create_dir_all(path).unwrap();
        fs::write(
            path.join("Bookmarks"),
            format!(
                r#"{{"roots":{{"bookmark_bar":{{"children":[{{"type":"url","name":"Site","url":"{url}"}}]}}}}}}"#
            ),
        )
        .unwrap();
    }

    #[test]
    fn a_chromium_folder_gives_every_profile_and_a_single_profile_gives_itself() {
        let dir = tempfile::tempdir().unwrap();
        chromium_profile(&dir.path().join("Default"), "https://www.rust-lang.org/");
        chromium_profile(&dir.path().join("Profile 1"), "https://www.reddit.com/");

        let all = read_folder(dir.path()).unwrap();
        assert_eq!(all.len(), 2);
        assert!(all.iter().all(|(_, found)| found.bookmarks.len() == 1));
        assert_ne!(all[0].0, all[1].0);

        let one = read_folder(&dir.path().join("Profile 1")).unwrap();
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].1.bookmarks[0].url, "https://www.reddit.com/");
    }

    #[test]
    fn a_folder_never_opens_saved_passwords_and_counts_them() {
        let dir = tempfile::tempdir().unwrap();
        let profile = dir.path().join("Default");
        chromium_profile(&profile, "https://www.rust-lang.org/");
        let logins = rusqlite::Connection::open(profile.join("Login Data")).unwrap();
        logins
            .execute_batch(
                "CREATE TABLE logins (origin_url TEXT, username_value TEXT, password_value BLOB, blacklisted_by_user INTEGER);",
            )
            .unwrap();
        logins
            .execute(
                "INSERT INTO logins VALUES ('https://a.example/', 'me', ?1, 0)",
                [b"v10sealedsealedsealed".to_vec()],
            )
            .unwrap();
        drop(logins);

        let found = read_folder(dir.path()).unwrap().remove(0).1;
        assert!(found.credentials.is_empty());
        assert_eq!(found.unreadable_passwords, 1);
    }

    #[test]
    fn a_firefox_profile_or_the_folder_of_profiles_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let profile = dir.path().join("ab12cd34.default-release");
        fs::create_dir(&profile).unwrap();
        let places = rusqlite::Connection::open(profile.join("places.sqlite")).unwrap();
        places
            .execute_batch(
                "CREATE TABLE moz_places (id INTEGER PRIMARY KEY, url TEXT, title TEXT, visit_count INTEGER);
                 CREATE TABLE moz_bookmarks (id INTEGER PRIMARY KEY, type INTEGER, fk INTEGER, title TEXT);
                 INSERT INTO moz_places VALUES (1, 'https://www.reddit.com/', 'Reddit', 12);",
            )
            .unwrap();
        drop(places);

        assert_eq!(read_folder(dir.path()).unwrap().len(), 1);
        assert_eq!(read_folder(&profile).unwrap().len(), 1);
    }

    #[test]
    fn a_folder_with_no_browser_in_it_says_so() {
        let dir = tempfile::tempdir().unwrap();
        assert!(read_folder(dir.path()).is_err());
    }

    #[test]
    fn the_sandbox_container_is_looked_through_to_the_real_home() {
        let inside = roots_in(Path::new("/Users/me/Library/Containers/app.example/Data"))
            .outside_container();
        assert_eq!(inside.home, Path::new("/Users/me"));
        assert_eq!(inside.config, Path::new("/Users/me/.config"));
        let plain = roots_in(Path::new("/Users/me")).outside_container();
        assert_eq!(plain.home, Path::new("/Users/me"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn folder_choices_name_where_each_browser_keeps_its_data() {
        let choices = folder_choices(&roots_in(Path::new("/Users/me")));
        let hint = |id: &str| choices.iter().find(|c| c.id == id).map(|c| c.hint.clone());
        assert_eq!(
            hint("chrome").as_deref(),
            Some("~/Library/Application Support/Google/Chrome")
        );
        assert_eq!(hint("safari").as_deref(), Some("~/Library/Safari"));
        assert_eq!(
            hint("dia").as_deref(),
            Some("~/Library/Application Support/Dia/User Data")
        );
        assert_eq!(
            start_folder(&roots_in(Path::new("/Users/me")), "chrome"),
            Some(PathBuf::from(
                "/Users/me/Library/Application Support/Google/Chrome"
            ))
        );
        assert_eq!(
            start_folder(&roots_in(Path::new("/Users/me")), "../etc"),
            None
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn dia_is_detected_read_and_offered_as_a_folder() {
        let home = tempfile::tempdir().unwrap();
        let roots = roots_in(home.path());
        let user_data = home
            .path()
            .join("Library/Application Support/Dia/User Data");
        chromium_profile(&user_data.join("Default"), "https://www.rust-lang.org/");
        chromium_profile(&user_data.join("Profile 1"), "https://www.reddit.com/");

        let detected = detect(&roots);
        let dia = detected.iter().find(|entry| entry.id == "dia").unwrap();
        assert_eq!(dia.name, "Dia");
        let profiles: Vec<&str> = dia.profiles.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(profiles, ["Default", "Profile 1"]);

        let found = read(&roots, "dia", "Profile 1").unwrap();
        assert_eq!(found.bookmarks[0].url, "https://www.reddit.com/");
        assert!(read(&roots, "dia", "Profile 9").is_err());

        let folder = folder_choices(&roots)
            .into_iter()
            .find(|choice| choice.id == "dia")
            .unwrap();
        assert_eq!(folder.hint, "~/Library/Application Support/Dia/User Data");
        assert_eq!(read_folder(&user_data).unwrap().len(), 2);
    }
}
