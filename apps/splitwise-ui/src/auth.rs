//! Auth session state. On web, the session is persisted to `localStorage` so a
//! browser refresh does not send the user back to the login page. Native builds
//! currently keep the session in memory only.

use serde::{Deserialize, Serialize};

#[cfg(target_arch = "wasm32")]
const STORAGE_KEY: &str = "splitwise.auth.session";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuthSession {
    pub token: String,
    pub user_id: String,
    pub name: String,
    pub email: Option<String>,
    pub avatar_url: Option<String>,
}

impl AuthSession {
    /// Build a session from an API `AuthResponse`, defaulting the display name.
    pub fn from_response(resp: splitwise_shared::auth::AuthResponse) -> Self {
        AuthSession {
            token: resp.token,
            user_id: resp.user_id,
            name: resp.name.unwrap_or_else(|| "You".to_string()),
            email: resp.email,
            avatar_url: resp.avatar_url,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct AuthState {
    pub session: Option<AuthSession>,
}

impl AuthState {
    /// Load the existing session if the current platform supports persistence.
    pub fn load() -> Self {
        AuthState {
            session: load_session(),
        }
    }

    /// Store the session and mark the user as logged in.
    pub fn set(&mut self, session: AuthSession) {
        persist_session(&session);
        self.session = Some(session);
    }

    /// Log out and remove the persisted session.
    pub fn clear(&mut self) {
        clear_session();
        self.session = None;
    }
}

fn load_session() -> Option<AuthSession> {
    let raw = read_storage()?;
    match serde_json::from_str::<AuthSession>(&raw) {
        Ok(session) => Some(session),
        Err(_) => {
            clear_session();
            None
        }
    }
}

fn persist_session(session: &AuthSession) {
    if let Ok(raw) = serde_json::to_string(session) {
        write_storage(&raw);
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

#[cfg(target_arch = "wasm32")]
fn clear_session() {
    if let Some(storage) =
        web_sys::window().and_then(|window| window.local_storage().ok().flatten())
    {
        let _ = storage.remove_item(STORAGE_KEY);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn clear_session() {}
