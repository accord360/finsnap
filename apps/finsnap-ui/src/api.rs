pub use finsnap_shared::auth::{
    AuthResponse, ConfirmEmailChangeRequest, ConfirmPasswordResetRequest,
    ConfirmPasswordSetupRequest, EmailLoginRequest, EmailSignupRequest, FacebookAuthRequest,
    GoogleAuthRequest, StartEmailChangeRequest, StartEmailChangeResponse,
    StartPasswordResetResponse, StartPasswordSetupRequest, StartPasswordSetupResponse,
    UpdateNameRequest,
};
pub use finsnap_shared::common::ListResponse;
pub use finsnap_shared::config::PublicConfig;
pub use finsnap_shared::expense::{
    CreateExpenseRequest, Expense, ExpenseResponse, PaymentInput, SplitInput, UpdateExpenseRequest,
};
pub use finsnap_shared::expense_tag::{
    CreateExpenseTagRequest, CreateGroupExpenseTagRequest, ExpenseTag, GroupExpenseTag,
    UpdateExpenseTagsRequest, UpdateGroupExpenseTagRequest, UpdateGroupExpenseTagsRequest,
};
pub use finsnap_shared::group::{
    AddMemberRequest, CreateGroupRequest, GroupInviteResponse, GroupMemberRole, GroupResponse,
    UpdateGroupMemberRoleRequest, UpdateGroupRequest,
};
pub use finsnap_shared::payment::{CreatePaymentRequest, Payment, SettlementAllocationInput};
pub use finsnap_shared::preferences::{Preferences, UserPreferences};
pub use finsnap_shared::settlement::SettlementView;
pub use finsnap_shared::user::{User, UserBalances};

use std::sync::OnceLock;

use reqwest::header::{HeaderMap, HeaderValue};

/// Default API origin used on native builds when `FINSNAP_API_BASE` isn't set
/// at build time. Android emulators reach the host machine via the special
/// `10.0.2.2` address; every other target uses `localhost`.
#[cfg(target_os = "android")]
const DEFAULT_API_BASE: &str = "http://10.0.2.2:3001";

#[cfg(not(target_os = "android"))]
const DEFAULT_API_BASE: &str = "http://localhost:3001";

/// Resolve the finsnap-api base URL once, lazily.
///
/// On deployed web builds the app is served at the root of a dedicated host and
/// the API under `/api` on the *same* host, so we derive the absolute base from
/// the browser origin at runtime (e.g. `https://finsnap.dev.awwwkshay.com/api`).
/// Local web development is different: `dx serve`/Docker serve the UI on
/// localhost while the API listens on port 3001, so local browser origins use
/// the build-time `FINSNAP_API_BASE` or the localhost default.
///
/// On native (desktop/mobile) there is no browser origin, so we fall back to
/// the build-time `FINSNAP_API_BASE` (baked by `build.rs` from `.env`) or the
/// localhost default. HTTPS still matters there: the JWT bearer token must
/// never travel over plaintext HTTP.
static BOOTSTRAP_API_BASE: OnceLock<String> = OnceLock::new();
static PUBLIC_API_BASE: OnceLock<String> = OnceLock::new();

fn bootstrap_api_base() -> &'static str {
    BOOTSTRAP_API_BASE.get_or_init(|| {
        #[cfg(target_arch = "wasm32")]
        if let Some(location) = web_sys::window().map(|w| w.location()) {
            let hostname = location.hostname().unwrap_or_default();
            if hostname != "localhost" && hostname != "127.0.0.1" {
                if let Ok(origin) = location.origin() {
                    return format!("{origin}/api");
                }
            }
        }

        match option_env!("FINSNAP_API_BASE") {
            Some(v) => v.to_string(),
            None => DEFAULT_API_BASE.to_string(),
        }
    })
}

fn resolved_api_base() -> &'static str {
    PUBLIC_API_BASE
        .get()
        .map(String::as_str)
        .unwrap_or_else(|| bootstrap_api_base())
}

/// Display handle for the API base, so existing `format!("{API_BASE}/…")` call
/// sites keep working while the value is resolved lazily at runtime.
pub struct ApiBase;

impl std::fmt::Display for ApiBase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(resolved_api_base())
    }
}

/// Base URL of the finsnap-api. See [`resolved_api_base`] for how it's derived.
pub const API_BASE: ApiBase = ApiBase;

/// Shared HTTP client. `reqwest` uses the browser `fetch` API on wasm and
/// hyper/tokio on native, so this same code path works on web, desktop and
/// mobile. The client is internally reference-counted and cheap to reuse.
fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        let mut headers = HeaderMap::new();
        if resolved_api_base().contains(".ngrok-free.") {
            headers.insert(
                "ngrok-skip-browser-warning",
                HeaderValue::from_static("true"),
            );
        }

        reqwest::Client::builder()
            .default_headers(headers)
            .build()
            .expect("failed to build HTTP client")
    })
}

/// Build an authenticated request for protected endpoints. Attaches
/// `Authorization: Bearer <jwt>` using the current session token.
fn auth_request(method: reqwest::Method, url: String) -> reqwest::RequestBuilder {
    let mut req = client().request(method, url);
    if let Some(token) = crate::auth::current_token() {
        req = req.bearer_auth(token);
    }
    req
}

// ── Auth ──────────────────────────────────────────────────────────────────────

pub async fn fetch_public_config() -> Result<PublicConfig, String> {
    let resp = client()
        .get(format!("{}/public/config", bootstrap_api_base()))
        .send()
        .await
        .map_err(|e| format!("could not reach FinSnap: {e}"))?;
    if resp.status().is_success() {
        let mut config: PublicConfig = resp.json().await.map_err(|e| e.to_string())?;
        let parsed = reqwest::Url::parse(&config.public_api_url)
            .map_err(|_| "server returned an invalid public API URL".to_string())?;
        if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
            return Err("server returned an invalid public API URL".to_string());
        }
        config.public_api_url = config.public_api_url.trim_end_matches('/').to_string();
        let _ = PUBLIC_API_BASE.set(config.public_api_url.clone());
        Ok(config)
    } else {
        Err(auth_error(resp).await)
    }
}

/// Parse an error body of the shape `{ "error": "..." }` into a friendly string,
/// falling back to the HTTP status when the body isn't the expected shape.
async fn auth_error(resp: reqwest::Response) -> String {
    let status = resp.status();
    match resp.json::<serde_json::Value>().await {
        Ok(v) => v
            .get("error")
            .and_then(|e| e.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("request failed (HTTP {status})")),
        Err(_) => format!("request failed (HTTP {status})"),
    }
}

pub async fn signup(name: &str, email: &str, password: &str) -> Result<AuthResponse, String> {
    let body = EmailSignupRequest {
        name: name.to_string(),
        email: email.to_string(),
        password: password.to_string(),
    };
    let resp = client()
        .post(format!("{API_BASE}/public/auth/signup"))
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(auth_error(resp).await)
    }
}

pub async fn login(email: &str, password: &str) -> Result<AuthResponse, String> {
    let body = EmailLoginRequest {
        email: email.to_string(),
        password: password.to_string(),
    };
    let resp = client()
        .post(format!("{API_BASE}/public/auth/login"))
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(auth_error(resp).await)
    }
}

pub async fn google_login(auth: crate::oauth::GoogleAuth) -> Result<AuthResponse, String> {
    let body = match auth {
        // Web JS SDK: the browser already has the access token.
        crate::oauth::GoogleAuth::AccessToken(access_token) => GoogleAuthRequest {
            id_token: None,
            access_token: Some(access_token),
            code: None,
            code_verifier: None,
            redirect_uri: None,
        },
        // Native loopback: send the code for the server to exchange.
        crate::oauth::GoogleAuth::Code {
            code,
            code_verifier,
            redirect_uri,
        } => GoogleAuthRequest {
            id_token: None,
            access_token: None,
            code: Some(code),
            code_verifier: Some(code_verifier),
            redirect_uri: Some(redirect_uri),
        },
    };
    let resp = client()
        .post(format!("{API_BASE}/public/auth/google"))
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(auth_error(resp).await)
    }
}

pub async fn start_password_setup(email: &str) -> Result<StartPasswordSetupResponse, String> {
    let body = StartPasswordSetupRequest {
        email: email.to_string(),
    };
    let resp = client()
        .post(format!("{API_BASE}/public/auth/password-setup/start"))
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(auth_error(resp).await)
    }
}

pub async fn confirm_password_setup(
    email: &str,
    otp: &str,
    password: &str,
) -> Result<AuthResponse, String> {
    let body = ConfirmPasswordSetupRequest {
        email: email.to_string(),
        otp: otp.to_string(),
        password: password.to_string(),
    };
    let resp = client()
        .post(format!("{API_BASE}/public/auth/password-setup/confirm"))
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(auth_error(resp).await)
    }
}

/// Email an OTP to the logged-in user's own account to start a password reset.
/// Protected route — the server reads the caller's email from their session.
pub async fn start_password_reset() -> Result<StartPasswordResetResponse, String> {
    let resp = auth_request(
        reqwest::Method::POST,
        format!("{API_BASE}/auth/password-reset/start"),
    )
    .send()
    .await
    .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(auth_error(resp).await)
    }
}

/// Complete a password reset with the emailed OTP and a new password. Returns a
/// fresh `AuthResponse` (new JWT) so the session stays valid.
pub async fn confirm_password_reset(otp: &str, password: &str) -> Result<AuthResponse, String> {
    let body = ConfirmPasswordResetRequest {
        otp: otp.to_string(),
        password: password.to_string(),
    };
    let resp = auth_request(
        reqwest::Method::POST,
        format!("{API_BASE}/auth/password-reset/confirm"),
    )
    .json(&body)
    .send()
    .await
    .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(auth_error(resp).await)
    }
}

/// Update the logged-in user's display name. Returns a fresh `AuthResponse`.
pub async fn update_name(name: &str) -> Result<AuthResponse, String> {
    let body = UpdateNameRequest {
        name: name.to_string(),
    };
    let resp = auth_request(reqwest::Method::POST, format!("{API_BASE}/profile/name"))
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(auth_error(resp).await)
    }
}

/// Email an OTP to a new address to begin an email change.
pub async fn start_email_change(new_email: &str) -> Result<StartEmailChangeResponse, String> {
    let body = StartEmailChangeRequest {
        new_email: new_email.to_string(),
    };
    let resp = auth_request(
        reqwest::Method::POST,
        format!("{API_BASE}/auth/email-change/start"),
    )
    .json(&body)
    .send()
    .await
    .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(auth_error(resp).await)
    }
}

/// Complete an email change with the OTP sent to the new address. Returns a
/// fresh `AuthResponse` carrying the updated email.
pub async fn confirm_email_change(new_email: &str, otp: &str) -> Result<AuthResponse, String> {
    let body = ConfirmEmailChangeRequest {
        new_email: new_email.to_string(),
        otp: otp.to_string(),
    };
    let resp = auth_request(
        reqwest::Method::POST,
        format!("{API_BASE}/auth/email-change/confirm"),
    )
    .json(&body)
    .send()
    .await
    .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(auth_error(resp).await)
    }
}

pub async fn facebook_login(auth: crate::oauth::FacebookAuth) -> Result<AuthResponse, String> {
    let body = match auth {
        // Web JS SDK: the browser already has the access token.
        crate::oauth::FacebookAuth::AccessToken(access_token) => FacebookAuthRequest {
            access_token: Some(access_token),
            code: None,
            redirect_uri: None,
        },
        // Native loopback: send the code for the server to exchange.
        crate::oauth::FacebookAuth::Code { code, redirect_uri } => FacebookAuthRequest {
            access_token: None,
            code: Some(code),
            redirect_uri: Some(redirect_uri),
        },
    };
    let resp = client()
        .post(format!("{API_BASE}/public/auth/facebook"))
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(auth_error(resp).await)
    }
}

// ── Protected API ─────────────────────────────────────────────────────────────

pub async fn fetch_users() -> Result<Vec<User>, String> {
    let resp = auth_request(reqwest::Method::GET, format!("{API_BASE}/users"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let list: ListResponse<User> = resp.json().await.map_err(|e| e.to_string())?;
    Ok(list.data)
}

pub async fn fetch_expenses() -> Result<Vec<Expense>, String> {
    let resp = auth_request(reqwest::Method::GET, format!("{API_BASE}/expenses"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let list: ListResponse<Expense> = resp.json().await.map_err(|e| e.to_string())?;
    Ok(list.data)
}

pub async fn fetch_expense(id: &str) -> Result<ExpenseResponse, String> {
    let resp = auth_request(reqwest::Method::GET, format!("{API_BASE}/expenses/{id}"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn fetch_expense_tags() -> Result<Vec<ExpenseTag>, String> {
    let resp = auth_request(reqwest::Method::GET, format!("{API_BASE}/expense-tags"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        let list: ListResponse<ExpenseTag> = resp.json().await.map_err(|e| e.to_string())?;
        Ok(list.data)
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn create_expense_tag(name: &str) -> Result<ExpenseTag, String> {
    let resp = auth_request(reqwest::Method::POST, format!("{API_BASE}/expense-tags"))
        .json(&CreateExpenseTagRequest {
            name: name.to_string(),
        })
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn update_expense_tags(
    expense_id: &str,
    tag_ids: Vec<uuid::Uuid>,
) -> Result<Vec<ExpenseTag>, String> {
    let resp = auth_request(
        reqwest::Method::PUT,
        format!("{API_BASE}/expenses/{expense_id}/tags"),
    )
    .json(&UpdateExpenseTagsRequest { tag_ids })
    .send()
    .await
    .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        let list: ListResponse<ExpenseTag> = resp.json().await.map_err(|e| e.to_string())?;
        Ok(list.data)
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn fetch_group_expense_tags(group_id: &str) -> Result<Vec<GroupExpenseTag>, String> {
    let resp = auth_request(
        reqwest::Method::GET,
        format!("{API_BASE}/groups/{group_id}/expense-tags"),
    )
    .send()
    .await
    .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        let list: ListResponse<GroupExpenseTag> = resp.json().await.map_err(|e| e.to_string())?;
        Ok(list.data)
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn create_group_expense_tag(
    group_id: &str,
    name: &str,
) -> Result<GroupExpenseTag, String> {
    let resp = auth_request(
        reqwest::Method::POST,
        format!("{API_BASE}/groups/{group_id}/expense-tags"),
    )
    .json(&CreateGroupExpenseTagRequest {
        name: name.to_string(),
    })
    .send()
    .await
    .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn update_group_expense_tag(
    group_id: &str,
    tag_id: &str,
    name: &str,
) -> Result<GroupExpenseTag, String> {
    let resp = auth_request(
        reqwest::Method::PUT,
        format!("{API_BASE}/groups/{group_id}/expense-tags/{tag_id}"),
    )
    .json(&UpdateGroupExpenseTagRequest {
        name: name.to_string(),
    })
    .send()
    .await
    .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn delete_group_expense_tag(group_id: &str, tag_id: &str) -> Result<(), String> {
    let resp = auth_request(
        reqwest::Method::DELETE,
        format!("{API_BASE}/groups/{group_id}/expense-tags/{tag_id}"),
    )
    .send()
    .await
    .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn update_expense_group_tags(
    expense_id: &str,
    tag_ids: Vec<uuid::Uuid>,
) -> Result<Vec<GroupExpenseTag>, String> {
    let resp = auth_request(
        reqwest::Method::PUT,
        format!("{API_BASE}/expenses/{expense_id}/group-tags"),
    )
    .json(&UpdateGroupExpenseTagsRequest { tag_ids })
    .send()
    .await
    .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        let list: ListResponse<GroupExpenseTag> = resp.json().await.map_err(|e| e.to_string())?;
        Ok(list.data)
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn fetch_balances() -> Result<UserBalances, String> {
    let resp = auth_request(reqwest::Method::GET, format!("{API_BASE}/friends"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn fetch_preferences() -> Result<UserPreferences, String> {
    let resp = auth_request(reqwest::Method::GET, format!("{API_BASE}/preferences"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn update_preferences(body: &Preferences) -> Result<UserPreferences, String> {
    let resp = auth_request(reqwest::Method::PUT, format!("{API_BASE}/preferences"))
        .json(body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn fetch_groups() -> Result<Vec<GroupResponse>, String> {
    let resp = auth_request(reqwest::Method::GET, format!("{API_BASE}/groups"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let list: ListResponse<GroupResponse> = resp.json().await.map_err(|e| e.to_string())?;
    Ok(list.data)
}

pub async fn create_expense(body: &CreateExpenseRequest) -> Result<ExpenseResponse, String> {
    let resp = auth_request(reqwest::Method::POST, format!("{API_BASE}/expenses"))
        .json(body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn create_group(body: &CreateGroupRequest) -> Result<GroupResponse, String> {
    let resp = auth_request(reqwest::Method::POST, format!("{API_BASE}/groups"))
        .json(body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn update_expense(
    id: &str,
    body: &UpdateExpenseRequest,
) -> Result<ExpenseResponse, String> {
    let resp = auth_request(reqwest::Method::PUT, format!("{API_BASE}/expenses/{id}"))
        .json(body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn delete_expense(id: &str) -> Result<(), String> {
    let resp = auth_request(reqwest::Method::DELETE, format!("{API_BASE}/expenses/{id}"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn update_group(id: &str, body: &UpdateGroupRequest) -> Result<GroupResponse, String> {
    let resp = auth_request(reqwest::Method::PUT, format!("{API_BASE}/groups/{id}"))
        .json(body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn add_group_member(id: &str, body: &AddMemberRequest) -> Result<GroupResponse, String> {
    let resp = auth_request(
        reqwest::Method::POST,
        format!("{API_BASE}/groups/{id}/members"),
    )
    .json(body)
    .send()
    .await
    .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn remove_group_member(id: &str, user_id: &str) -> Result<(), String> {
    let resp = auth_request(
        reqwest::Method::DELETE,
        format!("{API_BASE}/groups/{id}/members/{user_id}"),
    )
    .send()
    .await
    .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn delete_group(id: &str) -> Result<(), String> {
    let resp = auth_request(reqwest::Method::DELETE, format!("{API_BASE}/groups/{id}"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn leave_group(id: &str) -> Result<(), String> {
    let resp = auth_request(
        reqwest::Method::POST,
        format!("{API_BASE}/groups/{id}/leave"),
    )
    .send()
    .await
    .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn update_group_member_role(
    group_id: &str,
    user_id: &str,
    role: GroupMemberRole,
) -> Result<finsnap_shared::group::GroupMember, String> {
    let resp = auth_request(
        reqwest::Method::PUT,
        format!("{API_BASE}/groups/{group_id}/members/{user_id}/role"),
    )
    .json(&UpdateGroupMemberRoleRequest { role })
    .send()
    .await
    .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn create_group_invite(id: &str) -> Result<GroupInviteResponse, String> {
    let resp = auth_request(
        reqwest::Method::POST,
        format!("{API_BASE}/groups/{id}/invites"),
    )
    .send()
    .await
    .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn join_group_invite(token: &str) -> Result<GroupResponse, String> {
    let resp = auth_request(
        reqwest::Method::POST,
        format!("{API_BASE}/group-invites/{token}/join"),
    )
    .send()
    .await
    .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn create_payment(body: &CreatePaymentRequest) -> Result<Payment, String> {
    let resp = auth_request(reqwest::Method::POST, format!("{API_BASE}/payments"))
        .json(body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(api_error(resp).await)
    }
}

pub async fn list_settlements() -> Result<Vec<SettlementView>, String> {
    let resp = auth_request(reqwest::Method::GET, format!("{API_BASE}/settlements"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let list: ListResponse<SettlementView> = resp.json().await.map_err(|e| e.to_string())?;
    Ok(list.data)
}

async fn api_error(resp: reqwest::Response) -> String {
    let status = resp.status();
    match resp.json::<serde_json::Value>().await {
        Ok(v) => v
            .get("error")
            .and_then(|e| e.as_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("request failed (HTTP {status})")),
        Err(_) => format!("request failed (HTTP {status})"),
    }
}
