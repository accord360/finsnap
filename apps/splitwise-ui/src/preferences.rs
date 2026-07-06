//! User preferences (currency, theme, notifications). On web the preferences
//! are persisted to `localStorage` so they survive a refresh; native builds
//! keep them in memory only.

use serde::{Deserialize, Serialize};
use std::sync::RwLock;

#[cfg(target_arch = "wasm32")]
const STORAGE_KEY: &str = "splitwise.preferences";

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

/// Supported currencies for display formatting. The symbol is used as a prefix
/// on money strings (e.g. `$12.34`, `€12.34`). Add more here as needed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Currency {
    Usd,
    Eur,
    Gbp,
    Inr,
    Jpy,
    Cad,
    Aud,
}

impl Currency {
    pub fn all() -> Vec<Self> {
        vec![
            Self::Usd,
            Self::Eur,
            Self::Gbp,
            Self::Inr,
            Self::Jpy,
            Self::Cad,
            Self::Aud,
        ]
    }
    pub fn symbol(&self) -> &'static str {
        match self {
            Self::Usd => "$",
            Self::Eur => "€",
            Self::Gbp => "£",
            Self::Inr => "₹",
            Self::Jpy => "¥",
            Self::Cad => "C$",
            Self::Aud => "A$",
        }
    }
    pub fn code(&self) -> &'static str {
        match self {
            Self::Usd => "USD",
            Self::Eur => "EUR",
            Self::Gbp => "GBP",
            Self::Inr => "INR",
            Self::Jpy => "JPY",
            Self::Cad => "CAD",
            Self::Aud => "AUD",
        }
    }
    pub fn label(&self) -> String {
        format!("{} ({})", self.code(), self.symbol())
    }
    /// Number of decimal places to display. JPY has no minor unit.
    pub fn decimals(&self) -> usize {
        match self {
            Self::Jpy => 0,
            _ => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Theme {
    Light,
    Dark,
    System,
}

impl Theme {
    pub fn all() -> Vec<Self> {
        vec![Self::Light, Self::Dark, Self::System]
    }
    pub fn label(&self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
            Self::System => "System",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NotificationState {
    On,
    Off,
}

impl NotificationState {
    pub fn is_on(&self) -> bool {
        matches!(self, Self::On)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Preferences {
    pub currency: Currency,
    pub theme: Theme,
    pub notifications: NotificationState,
}

impl Default for Preferences {
    fn default() -> Self {
        Preferences {
            currency: Currency::Usd,
            theme: Theme::System,
            notifications: NotificationState::On,
        }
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
