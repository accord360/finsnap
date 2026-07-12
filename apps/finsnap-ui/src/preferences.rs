//! User preferences (currency, theme, notifications). On web the preferences
//! are persisted to `localStorage` so they survive a refresh; native builds
//! keep them in memory only.

pub use finsnap_shared::preferences::{Currency, NotificationState, Preferences, Theme};

use std::sync::RwLock;

#[cfg(target_arch = "wasm32")]
const STORAGE_KEY: &str = "finsnap.preferences";

/// In-memory cache of the active preferences so money formatting and other
/// hot paths don't re-read + parse localStorage on every call. Updated on load
/// and whenever `PreferencesState::update` runs.
static CACHED: RwLock<Option<Preferences>> = RwLock::new(None);

fn cache_get() -> Preferences {
    if let Ok(guard) = CACHED.read() {
        if let Some(p) = guard.as_ref() {
            return *p;
        }
    }
    // Cold path: load from storage and populate the cache.
    let p = load_prefs();
    if let Ok(mut guard) = CACHED.write() {
        *guard = Some(p);
    }
    p
}

fn cache_put(p: Preferences) {
    if let Ok(mut guard) = CACHED.write() {
        *guard = Some(p);
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PreferencesState {
    pub prefs: Preferences,
}

impl PreferencesState {
    pub fn load() -> Self {
        let prefs = load_prefs();
        cache_put(prefs);
        apply_theme(prefs.theme);
        PreferencesState { prefs }
    }

    pub fn set(&mut self, prefs: Preferences) {
        cache_put(prefs);
        apply_theme(prefs.theme);
        persist_prefs(&prefs);
        self.prefs = prefs;
    }

    /// Update a single field, persist, and re-apply theme if needed.
    pub fn update(&mut self, prefs: Preferences) {
        self.set(prefs);
    }
}

pub fn current_currency() -> Currency {
    cache_get().currency
}

fn load_prefs() -> Preferences {
    let raw = match read_storage() {
        Some(s) => s,
        None => return Preferences::default(),
    };
    serde_json::from_str::<Preferences>(&raw).unwrap_or_default()
}

fn persist_prefs(prefs: &Preferences) {
    if let Ok(raw) = serde_json::to_string(prefs) {
        write_storage(&raw);
    }
}

/// Apply the theme to the document root (web only). Toggles a `dark` class on
/// the `<html>` element so CSS can branch on it. On native this is a no-op.
fn apply_theme(theme: Theme) {
    #[cfg(target_arch = "wasm32")]
    {
        let Some(window) = web_sys::window() else {
            return;
        };
        let Some(document) = window.document() else {
            return;
        };
        let Some(html) = document.document_element() else {
            return;
        };
        let dark = match theme {
            Theme::Light => false,
            Theme::Dark => true,
            Theme::System => window
                .match_media("(prefers-color-scheme: dark)")
                .ok()
                .flatten()
                .map(|m| m.matches())
                .unwrap_or(false),
        };
        // Use set_attribute so we only depend on the `Element` feature (class_list
        // would require enabling `DomTokenList`). Preserve any existing classes.
        let existing = html.get_attribute("class").unwrap_or_default();
        let mut classes: Vec<&str> = existing.split_whitespace().collect();
        classes.retain(|c| *c != "dark");
        if dark {
            classes.push("dark");
        }
        let _ = html.set_attribute("class", &classes.join(" "));
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = theme;
    }
}

#[cfg(target_arch = "wasm32")]
fn read_storage() -> Option<String> {
    web_sys::window()
        .and_then(|window| window.local_storage().ok().flatten())
        .and_then(|storage| storage.get_item(STORAGE_KEY).ok().flatten())
}

#[cfg(not(target_arch = "wasm32"))]
fn read_storage() -> Option<String> {
    None
}

#[cfg(target_arch = "wasm32")]
fn write_storage(value: &str) {
    if let Some(storage) =
        web_sys::window().and_then(|window| window.local_storage().ok().flatten())
    {
        let _ = storage.set_item(STORAGE_KEY, value);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn write_storage(_value: &str) {}
