//! Browser-side OAuth glue. We can't call the Google/Meta JS SDKs directly from
//! WASM, so we drive them through `document::eval`: the injected JS runs the
//! provider's popup flow and sends the resulting access token back to Rust.

use dioxus::prelude::*;

/// Google OAuth client ID (same one the API validates against).
/// The origin serving this app (http://localhost:3000) must be listed as an
/// "Authorized JavaScript origin" for this client in the Google Cloud console.
pub const GOOGLE_CLIENT_ID: &str =
    "927358316150-eir47746nb0t08c6g1q3ddmqj54df48d.apps.googleusercontent.com";

/// Meta/Facebook app ID. Fill this in (and add your origin to the app's allowed
/// domains) to enable Facebook login. Left empty → the button reports it's not
/// configured instead of opening a broken popup.
pub const FACEBOOK_APP_ID: &str = "";

/// Run the given JS (which drives a provider popup and calls `dioxus.send`) and
/// read the `{ token } | { error }` message it sends back.
async fn run_and_recv_token(script: String) -> Result<String, String> {
    let mut eval = document::eval(&script);
    let value: serde_json::Value = eval.recv().await.map_err(|e| format!("{e:?}"))?;
    if let Some(token) = value.get("token").and_then(|t| t.as_str()) {
        Ok(token.to_string())
    } else {
        let msg = value
            .get("error")
            .and_then(|e| e.as_str())
            .unwrap_or("authentication failed")
            .to_string();
        Err(msg)
    }
}

/// Open Google's OAuth popup and return an access token.
pub async fn google_access_token() -> Result<String, String> {
    let script = GOOGLE_JS.replace("__CLIENT_ID__", GOOGLE_CLIENT_ID);
    run_and_recv_token(script).await
}

/// Open Facebook's login popup and return an access token.
pub async fn facebook_access_token() -> Result<String, String> {
    if FACEBOOK_APP_ID.is_empty() {
        return Err(
            "Facebook login isn't configured yet — set FACEBOOK_APP_ID in oauth.rs".to_string(),
        );
    }
    let script = FACEBOOK_JS.replace("__APP_ID__", FACEBOOK_APP_ID);
    run_and_recv_token(script).await
}

const GOOGLE_JS: &str = r#"
async function run() {
  if (!(window.google && google.accounts && google.accounts.oauth2)) {
    await new Promise((resolve, reject) => {
      const existing = document.getElementById('gis-script');
      if (existing) { existing.addEventListener('load', resolve); existing.addEventListener('error', reject); return; }
      const s = document.createElement('script');
      s.src = 'https://accounts.google.com/gsi/client';
      s.id = 'gis-script'; s.async = true; s.defer = true;
      s.onload = resolve; s.onerror = () => reject(new Error('failed to load Google script'));
      document.head.appendChild(s);
    });
  }
  const client = google.accounts.oauth2.initTokenClient({
    client_id: '__CLIENT_ID__',
    scope: 'openid email profile',
    callback: (resp) => {
      if (resp && resp.access_token) { dioxus.send({ token: resp.access_token }); }
      else { dioxus.send({ error: 'no access token returned by Google' }); }
    },
    error_callback: (err) => { dioxus.send({ error: (err && err.message) || 'Google sign-in cancelled' }); },
  });
  client.requestAccessToken();
}
run().catch(e => dioxus.send({ error: String(e) }));
"#;

const FACEBOOK_JS: &str = r#"
async function run() {
  if (!window.FB) {
    await new Promise((resolve, reject) => {
      const s = document.createElement('script');
      s.src = 'https://connect.facebook.net/en_US/sdk.js';
      s.async = true; s.defer = true;
      s.onload = resolve; s.onerror = () => reject(new Error('failed to load Facebook SDK'));
      document.head.appendChild(s);
    });
    FB.init({ appId: '__APP_ID__', version: 'v19.0', cookie: true, xfbml: false });
  }
  FB.login((response) => {
    if (response.authResponse && response.authResponse.accessToken) {
      dioxus.send({ token: response.authResponse.accessToken });
    } else {
      dioxus.send({ error: 'Facebook login cancelled' });
    }
  }, { scope: 'email,public_profile' });
}
run().catch(e => dioxus.send({ error: String(e) }));
"#;
