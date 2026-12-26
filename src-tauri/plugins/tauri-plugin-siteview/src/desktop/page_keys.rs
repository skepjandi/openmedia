//! The app's shortcuts while a page has the keyboard, on Windows and Linux. WebView2 reads keys in
//! its own process, and GTK switches off the accelerators of a hidden menu bar, so the app's menu
//! never sees a key pressed in a page. Each page view therefore compares the keys it is told of with
//! this list, which the app keeps equal to its menu.

use std::sync::{Arc, PoisonError, RwLock};

/// A key as Windows names it (a virtual-key code), with the modifiers held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyPress {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: u32,
}

impl KeyPress {
    /// Reads a menu accelerator such as `CmdOrCtrl+Shift+T`. None when it names a key or a modifier
    /// a page view cannot tell apart.
    fn parse(accelerator: &str) -> Option<Self> {
        let (modifiers, key) = match accelerator.strip_suffix("++") {
            Some(modifiers) => (modifiers, "="),
            None => accelerator.rsplit_once('+').unwrap_or(("", accelerator)),
        };
        let mut press = Self {
            ctrl: false,
            alt: false,
            shift: false,
            key: virtual_key(key)?,
        };
        for modifier in modifiers.split('+').filter(|name| !name.is_empty()) {
            match modifier {
                "CmdOrCtrl" | "Ctrl" => press.ctrl = true,
                "Alt" => press.alt = true,
                "Shift" => press.shift = true,
                _ => return None,
            }
        }
        Some(press)
    }
}

/// The virtual-key code of a key by the name menu accelerators use.
pub fn virtual_key(name: &str) -> Option<u32> {
    let mut chars = name.chars();
    if let (Some(only), None) = (chars.next(), chars.next()) {
        return match only {
            'A'..='Z' | '0'..='9' => Some(u32::from(only)),
            ';' => Some(0xBA),
            '=' => Some(0xBB),
            ',' => Some(0xBC),
            '-' => Some(0xBD),
            '.' => Some(0xBE),
            '/' => Some(0xBF),
            '`' => Some(0xC0),
            '[' => Some(0xDB),
            '\\' => Some(0xDC),
            ']' => Some(0xDD),
            '\'' => Some(0xDE),
            _ => None,
        };
    }
    if let Some(number) = name.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) {
        return (1..=12).contains(&number).then_some(0x6F + number);
    }
    match name {
        "Backspace" => Some(0x08),
        "Tab" => Some(0x09),
        "Enter" => Some(0x0D),
        "Escape" => Some(0x1B),
        "Space" => Some(0x20),
        "PageUp" => Some(0x21),
        "PageDown" => Some(0x22),
        "End" => Some(0x23),
        "Home" => Some(0x24),
        "Left" => Some(0x25),
        "Up" => Some(0x26),
        "Right" => Some(0x27),
        "Down" => Some(0x28),
        "Insert" => Some(0x2D),
        "Delete" => Some(0x2E),
        _ => None,
    }
}

type Run = Arc<dyn Fn(&str) + Send + Sync>;

/// The shortcuts and what to do with the id of the one pressed.
pub struct PageKeys {
    keys: Vec<(KeyPress, String)>,
    run: Run,
}

impl PageKeys {
    /// `shortcuts` are pairs of a menu accelerator and an id.
    pub fn new(
        shortcuts: impl IntoIterator<Item = (String, String)>,
        run: impl Fn(&str) + Send + Sync + 'static,
    ) -> Self {
        let keys = shortcuts
            .into_iter()
            .filter_map(|(accelerator, id)| Some((KeyPress::parse(&accelerator)?, id)))
            .collect();
        Self {
            keys,
            run: Arc::new(run),
        }
    }

    fn id_of(&self, press: KeyPress) -> Option<&str> {
        self.keys
            .iter()
            .find(|(key, _)| *key == press)
            .map(|(_, id)| id.as_str())
    }
}

/// Shared with every page view, so a changed binding reaches the pages already open.
pub type SharedPageKeys = Arc<RwLock<Option<PageKeys>>>;

/// Runs the shortcut `press` is, and says whether there was one.
pub fn run(keys: &SharedPageKeys, press: KeyPress) -> bool {
    let chosen = {
        let keys = keys.read().unwrap_or_else(PoisonError::into_inner);
        keys.as_ref()
            .and_then(|keys| Some((keys.id_of(press)?.to_owned(), Arc::clone(&keys.run))))
    };
    let Some((id, run)) = chosen else {
        return false;
    };
    run(&id);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn press(ctrl: bool, alt: bool, shift: bool, key: u32) -> KeyPress {
        KeyPress {
            ctrl,
            alt,
            shift,
            key,
        }
    }

    #[test]
    fn a_key_in_a_page_runs_only_the_shortcut_with_exactly_its_modifiers() {
        let ran = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&ran);
        let shortcuts = [
            ("CmdOrCtrl+T", "tab.new"),
            ("CmdOrCtrl+Shift+T", "tab.reopen"),
            ("CmdOrCtrl+Alt+\\", "tile.addLeft"),
            ("Ctrl+Shift+Tab", "tab.prev"),
            ("F5", "nav.reload"),
        ]
        .map(|(keys, id)| (keys.to_owned(), id.to_owned()));
        let keys: SharedPageKeys =
            Arc::new(RwLock::new(Some(PageKeys::new(shortcuts, move |id| {
                seen.lock().unwrap().push(id.to_owned());
            }))));

        assert!(run(&keys, press(true, false, false, u32::from('T'))));
        assert!(run(&keys, press(true, false, true, u32::from('T'))));
        assert!(run(&keys, press(true, true, false, 0xDC)));
        assert!(run(&keys, press(true, false, true, 0x09)));
        assert!(run(&keys, press(false, false, false, 0x74)));
        assert!(!run(&keys, press(true, true, false, u32::from('T'))));
        assert!(!run(&keys, press(true, false, false, u32::from('C'))));
        assert_eq!(
            *ran.lock().unwrap(),
            [
                "tab.new",
                "tab.reopen",
                "tile.addLeft",
                "tab.prev",
                "nav.reload"
            ]
        );
    }

    #[test]
    fn an_accelerator_a_page_cannot_tell_apart_is_left_out() {
        assert_eq!(KeyPress::parse("Super+T"), None);
        assert_eq!(KeyPress::parse("CmdOrCtrl+é"), None);
        assert_eq!(KeyPress::parse("F13"), None);
        assert_eq!(
            KeyPress::parse("CmdOrCtrl++"),
            Some(press(true, false, false, 0xBB))
        );
    }
}
