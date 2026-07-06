pub use splitwise_shared::auth::{
    AuthResponse, ConfirmPasswordSetupRequest, EmailLoginRequest, EmailSignupRequest,
    FacebookAuthRequest, GoogleAuthRequest, StartPasswordSetupRequest, StartPasswordSetupResponse,
};
pub use splitwise_shared::common::ListResponse;
pub use splitwise_shared::expense::{
    CreateExpenseRequest, Expense, ExpenseResponse, PaymentInput, SplitInput, UpdateExpenseRequest,
};
pub use splitwise_shared::group::{
    AddMemberRequest, CreateGroupRequest, GroupResponse, UpdateGroupRequest,
};
pub use splitwise_shared::user::{CreateUserRequest, User, UserBalances};

use std::sync::OnceLock;

#[cfg(target_os = "android")]
pub const API_BASE: &str = "http://10.0.2.2:3001";

#[cfg(not(target_os = "android"))]
pub const API_BASE: &str = "http://localhost:3001";

/// Shared HTTP client. `reqwest` uses the browser `fetch` API on wasm and
/// hyper/tokio on native, so this same code path works on web, desktop and
/// mobile. The client is internally reference-counted and cheap to reuse.
fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(reqwest::Client::new)
}

// ── Auth ──────────────────────────────────────────────────────────────────────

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
        .post(format!("{API_BASE}/auth/signup"))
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
        .post(format!("{API_BASE}/auth/login"))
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

pub async fn google_login(access_token: &str) -> Result<AuthResponse, String> {
    let body = GoogleAuthRequest {
        id_token: None,
        access_token: Some(access_token.to_string()),
    };
    let resp = client()
        .post(format!("{API_BASE}/auth/google"))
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
        .post(format!("{API_BASE}/auth/password-setup/start"))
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
        .post(format!("{API_BASE}/auth/password-setup/confirm"))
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

pub async fn facebook_login(access_token: &str) -> Result<AuthResponse, String> {
    let body = FacebookAuthRequest {
        access_token: access_token.to_string(),
    };
    let resp = client()
        .post(format!("{API_BASE}/auth/facebook"))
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

pub async fn fetch_users() -> Result<Vec<User>, String> {
    let resp = client()
        .get(format!("{API_BASE}/users"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let list: ListResponse<User> = resp.json().await.map_err(|e| e.to_string())?;
    Ok(list.data)
}

pub async fn create_user(name: &str, email: &str) -> Result<User, String> {
    let body = CreateUserRequest {
        name: name.to_string(),
        email: email.to_string(),
    };
    let resp = client()
        .post(format!("{API_BASE}/users"))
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

pub async fn fetch_expenses() -> Result<Vec<Expense>, String> {
    let resp = client()
        .get(format!("{API_BASE}/expenses"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let list: ListResponse<Expense> = resp.json().await.map_err(|e| e.to_string())?;
    Ok(list.data)
}

pub async fn fetch_expense(id: &str) -> Result<ExpenseResponse, String> {
    let resp = client()
        .get(format!("{API_BASE}/expenses/{id}"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(format!("HTTP {}", resp.status()))
    }
}

pub async fn fetch_balances(user_id: &str) -> Result<UserBalances, String> {
    let resp = client()
        .get(format!("{API_BASE}/balances/{user_id}"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    resp.json().await.map_err(|e| e.to_string())
}

pub async fn fetch_groups() -> Result<Vec<GroupResponse>, String> {
    let resp = client()
        .get(format!("{API_BASE}/groups"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let list: ListResponse<GroupResponse> = resp.json().await.map_err(|e| e.to_string())?;
    Ok(list.data)
}

pub async fn create_expense(body: &CreateExpenseRequest) -> Result<ExpenseResponse, String> {
    let resp = client()
        .post(format!("{API_BASE}/expenses"))
        .json(body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(format!("HTTP {}", resp.status()))
    }
}

pub async fn create_group(body: &CreateGroupRequest) -> Result<GroupResponse, String> {
    let resp = client()
        .post(format!("{API_BASE}/groups"))
        .json(body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(format!("HTTP {}", resp.status()))
    }
}

pub async fn update_expense(
    id: &str,
    body: &UpdateExpenseRequest,
) -> Result<ExpenseResponse, String> {
    let resp = client()
        .put(format!("{API_BASE}/expenses/{id}"))
        .json(body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(format!("HTTP {}", resp.status()))
    }
}

pub async fn delete_expense(id: &str) -> Result<(), String> {
    let resp = client()
        .delete(format!("{API_BASE}/expenses/{id}"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(format!("HTTP {}", resp.status()))
    }
}

pub async fn update_group(id: &str, body: &UpdateGroupRequest) -> Result<GroupResponse, String> {
    let resp = client()
        .put(format!("{API_BASE}/groups/{id}"))
        .json(body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(format!("HTTP {}", resp.status()))
    }
}

pub async fn add_group_member(id: &str, body: &AddMemberRequest) -> Result<GroupResponse, String> {
    let resp = client()
        .post(format!("{API_BASE}/groups/{id}/members"))
        .json(body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        resp.json().await.map_err(|e| e.to_string())
    } else {
        Err(format!("HTTP {}", resp.status()))
    }
}

pub async fn remove_group_member(id: &str, user_id: &str) -> Result<(), String> {
    let resp = client()
        .delete(format!("{API_BASE}/groups/{id}/members/{user_id}"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(format!("HTTP {}", resp.status()))
    }
}

pub async fn delete_group(id: &str) -> Result<(), String> {
    let resp = client()
        .delete(format!("{API_BASE}/groups/{id}"))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if resp.status().is_success() {
        Ok(())
    } else {
        Err(format!("HTTP {}", resp.status()))
    }
}
