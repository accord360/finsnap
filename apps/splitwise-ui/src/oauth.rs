//! OAuth glue, split by platform.
//!
//! * **Web** (`feature = "web"`): drives Google's / Meta's browser JS SDKs
//!   through `document::eval`, exactly as before. This works because the page
//!   is served from a real `http(s)` origin that's registered as an authorised
//!   JavaScript origin in the provider console.
//! * **Native** (desktop + mobile, i.e. `not(feature = "web")`): the JS SDKs do
//!   *not* work inside the native WebView — the document origin is a custom
//!   scheme, and Google actively refuses OAuth inside embedded WebViews
//!   (`disallowed_useragent`). So instead we run the standard "OAuth 2.0 for
//!   Native Apps" flow (RFC 8252): PKCE + a `127.0.0.1` loopback redirect +
//!   the user's **system browser**. See [`native`].
//!
//! Both back-ends expose the same [`google_sign_in`] entry point (returning a
//! [`GoogleAuth`]) so the UI is platform-agnostic. The web SDK yields an access
//! token directly; the native loopback flow yields an authorization *code* that
//! the **server** exchanges for tokens — so the client secret never ships in the
//! app (see `apps/splitwise-api` `google_login`).
//!
//! `manual_url` is the fallback affordance: the native flow writes the provider's
//! authorise URL into it *before* it blocks on the loopback, so the landing page
//! can render a "open sign-in in your browser" link if the system browser can't
//! be launched automatically (notably on mobile, where auto-launch still needs
//! platform wiring — see [`native::open_browser`]).

/// Google OAuth **web** client ID, used by the browser JS SDK path.
/// The origin serving this app (e.g. `http://localhost:3000`) must be listed as
/// an "Authorized JavaScript origin" for this client in the Google Cloud console.
/// (Native builds use [`native`]'s own "Desktop app" client instead.)
#[cfg_attr(not(feature = "web"), allow(dead_code))]
pub const GOOGLE_CLIENT_ID: &str =
    "927358316150-eir47746nb0t08c6g1q3ddmqj54df48d.apps.googleusercontent.com";

/// Meta/Facebook app ID, injected at build time from `.env` (via `build.rs`).
/// Add your origin to the app's allowed domains in the Meta console to enable web
/// login. Empty → the button reports it's not configured instead of opening a
/// broken popup.
#[cfg_attr(not(feature = "web"), allow(dead_code))]
pub const FACEBOOK_APP_ID: &str = match option_env!("FACEBOOK_APP_ID") {
    Some(v) => v,
    None => "",
};

/// `true` when the app runs as a native binary (desktop/mobile) rather than in a
/// web browser. The UI reads this to tell the user that signing in will open
/// their system browser, and to show the manual fallback link.
pub const IS_NATIVE: bool = !cfg!(feature = "web");

/// The result of a Google sign-in attempt, handed to the API layer. The web JS
/// SDK yields an access token directly; the native loopback flow yields an
/// authorization code for the **server** to exchange (keeping the client secret
/// off the device).
// Each build constructs only one variant (web → AccessToken, native → Code), so
// the other reads as dead code per platform even though both are always matched.
#[allow(dead_code)]
pub enum GoogleAuth {
    AccessToken(String),
    Code {
        code: String,
        code_verifier: String,
        redirect_uri: String,
    },
}

/// The result of a Meta sign-in attempt. Web yields a user access token; native
/// yields an authorization code for the server to exchange (Facebook doesn't use
/// PKCE here — the server exchanges with the app secret).
#[allow(dead_code)] // each build constructs only one variant (web vs native)
pub enum FacebookAuth {
    AccessToken(String),
    Code { code: String, redirect_uri: String },
}

#[cfg(feature = "web")]
pub use web::{facebook_sign_in, google_sign_in};

#[cfg(not(feature = "web"))]
pub use native::{facebook_sign_in, google_sign_in};

// ─── Web: provider JS SDKs via document::eval ───────────────────────────────

#[cfg(feature = "web")]
mod web {
    use dioxus::prelude::*;

    /// Run the given JS (which drives a provider popup and calls `dioxus.send`)
    /// and read the `{ token } | { error }` message it sends back.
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
    ///
    /// `manual_url` is unused on web — the popup opens in the same browser, so
    /// there's no separate system browser to fall back to.
    pub async fn google_sign_in(
        _manual_url: Signal<Option<String>>,
    ) -> Result<super::GoogleAuth, String> {
        let script = GOOGLE_JS.replace("__CLIENT_ID__", super::GOOGLE_CLIENT_ID);
        run_and_recv_token(script)
            .await
            .map(super::GoogleAuth::AccessToken)
    }

    /// Open Facebook's login popup and return an access token.
    pub async fn facebook_sign_in(
        _manual_url: Signal<Option<String>>,
    ) -> Result<super::FacebookAuth, String> {
        if super::FACEBOOK_APP_ID.is_empty() {
            return Err(
                "Facebook login isn't configured yet — set FACEBOOK_APP_ID in .env".to_string(),
            );
        }
        let script = FACEBOOK_JS.replace("__APP_ID__", super::FACEBOOK_APP_ID);
        run_and_recv_token(script)
            .await
            .map(super::FacebookAuth::AccessToken)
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
}

// ─── Native: OAuth 2.0 for Native Apps (RFC 8252) ───────────────────────────

#[cfg(not(feature = "web"))]
mod native {
    use base64::Engine;
    use dioxus::prelude::*;
    use sha2::{Digest, Sha256};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// Google OAuth client for the **native** flow, injected at **build time**
    /// via `option_env!` (there's no useful runtime environment on wasm/mobile).
    ///
    /// This is a single **"Desktop app"** client, shared by desktop *and* mobile:
    /// the loopback flow below only works with a client type that permits
    /// `http://127.0.0.1:<port>` redirects, which is the Desktop type. Set it in
    /// `.env` (loaded by `build.rs`) and rebuild — Cargo re-runs on change:
    ///
    /// ```dotenv
    /// GOOGLE_DESKTOP_CLIENT_ID=…apps.googleusercontent.com
    /// GOOGLE_DESKTOP_CLIENT_SECRET=…
    /// ```
    const GOOGLE_NATIVE_CLIENT_ID: &str = match option_env!("GOOGLE_DESKTOP_CLIENT_ID") {
        Some(v) => v,
        None => "",
    };

    /// Open Google's consent screen in the system browser and return the
    /// authorization code (plus PKCE verifier) for the server to exchange. The
    /// client secret intentionally never lives in the app.
    pub async fn google_sign_in(
        manual_url: Signal<Option<String>>,
    ) -> Result<super::GoogleAuth, String> {
        if GOOGLE_NATIVE_CLIENT_ID.is_empty() {
            return Err(
                "Google sign-in isn't configured for this build — set \
                 GOOGLE_DESKTOP_CLIENT_ID in apps/splitwise-ui/.env and rebuild."
                    .to_string(),
            );
        }
        // Google "Desktop" clients accept any 127.0.0.1 port, so bind a random one.
        let (code, code_verifier, redirect_uri) = run_loopback(
            manual_url,
            "127.0.0.1:0",
            |port| format!("http://127.0.0.1:{port}"),
            google_authorize_url,
        )
        .await?;
        Ok(super::GoogleAuth::Code {
            code,
            code_verifier,
            redirect_uri,
        })
    }

    /// Facebook needs an exact, pre-registered redirect URI (no dynamic ports
    /// like Google's Desktop client), so the native Meta flow uses this fixed
    /// port. Add `http://localhost:8890/` to the Meta app's Valid OAuth Redirect
    /// URIs (Facebook Login → Settings).
    const FACEBOOK_REDIRECT_PORT: u16 = 8890;

    /// Open Meta's consent screen in the system browser and return the
    /// authorization code for the server to exchange (with the app secret).
    pub async fn facebook_sign_in(
        manual_url: Signal<Option<String>>,
    ) -> Result<super::FacebookAuth, String> {
        if super::FACEBOOK_APP_ID.is_empty() {
            return Err(
                "Facebook login isn't configured for this build — set \
                 FACEBOOK_APP_ID in apps/splitwise-ui/.env and rebuild."
                    .to_string(),
            );
        }
        // Fixed port + `localhost` host to match the URI registered with Meta.
        let (code, _verifier, redirect_uri) = run_loopback(
            manual_url,
            &format!("127.0.0.1:{FACEBOOK_REDIRECT_PORT}"),
            |_port| format!("http://localhost:{FACEBOOK_REDIRECT_PORT}/"),
            facebook_authorize_url,
        )
        .await?;
        Ok(super::FacebookAuth::Code { code, redirect_uri })
    }

    /// Shared RFC 8252 loopback: bind a listener, build the authorize URL, open
    /// the browser (or fall back to the manual link), and return the captured
    /// `(code, pkce_verifier, redirect_uri)`. Callers pick the bind address, how
    /// to render the redirect URI from the bound port, and the provider's
    /// authorize-URL builder — the code exchange itself happens on the server.
    async fn run_loopback(
        mut manual_url: Signal<Option<String>>,
        bind_addr: &str,
        build_redirect: impl Fn(u16) -> String,
        build_auth_url: impl Fn(&str, &str, &str) -> String,
    ) -> Result<(String, String, String), String> {
        let verifier = random_token(32);
        let challenge = code_challenge(&verifier);
        let state = random_token(16);

        // The redirect URI must match exactly in the token exchange, so we read
        // the bound port back (Google uses 0 = any; Facebook a fixed port).
        let listener = TcpListener::bind(bind_addr)
            .await
            .map_err(|e| format!("couldn't start the local sign-in listener: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("couldn't read the local sign-in port: {e}"))?
            .port();
        let redirect_uri = build_redirect(port);

        let auth_url = build_auth_url(&redirect_uri, &challenge, &state);

        // Surface the URL so the UI can offer a manual link, then best-effort
        // auto-open the system browser.
        manual_url.set(Some(auth_url.clone()));
        let _ = open_browser(&auth_url);

        let code = wait_for_code(listener, &state).await?;
        manual_url.set(None);

        Ok((code, verifier, redirect_uri))
    }

    fn google_authorize_url(redirect_uri: &str, challenge: &str, state: &str) -> String {
        let enc = urlencoding::encode;
        format!(
            "https://accounts.google.com/o/oauth2/v2/auth\
             ?client_id={}\
             &redirect_uri={}\
             &response_type=code\
             &scope={}\
             &code_challenge={}\
             &code_challenge_method=S256\
             &state={}\
             &prompt=select_account",
            enc(GOOGLE_NATIVE_CLIENT_ID),
            enc(redirect_uri),
            enc("openid email profile"),
            enc(challenge),
            enc(state),
        )
    }

    fn facebook_authorize_url(redirect_uri: &str, _challenge: &str, state: &str) -> String {
        let enc = urlencoding::encode;
        // No PKCE challenge: the server exchanges the code with the app secret.
        format!(
            "https://www.facebook.com/v19.0/dialog/oauth\
             ?client_id={}\
             &redirect_uri={}\
             &response_type=code\
             &scope={}\
             &state={}",
            enc(super::FACEBOOK_APP_ID),
            enc(redirect_uri),
            enc("email,public_profile"),
            enc(state),
        )
    }

    /// Accept a single loopback request, validate `state`, and pull out `code`.
    async fn wait_for_code(listener: TcpListener, state: &str) -> Result<String, String> {
        let (mut stream, _) = listener
            .accept()
            .await
            .map_err(|e| format!("sign-in redirect failed: {e}"))?;

        // The request line (`GET /?code=...&state=... HTTP/1.1`) is all we need;
        // read one bufferful, which comfortably covers it.
        let mut buf = [0u8; 4096];
        let n = stream
            .read(&mut buf)
            .await
            .map_err(|e| format!("couldn't read the sign-in redirect: {e}"))?;
        let request = String::from_utf8_lossy(&buf[..n]);

        let result = parse_redirect(&request, state);

        // Always answer the browser so the tab doesn't hang, tailoring the note
        // to whether we got a usable code.
        let body = match &result {
            Ok(_) => "Signed in — you can close this tab and return to Splitwise.",
            Err(_) => "Sign-in failed — you can close this tab and try again in Splitwise.",
        };
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n\
             Content-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body,
        );
        let _ = stream.write_all(response.as_bytes()).await;
        let _ = stream.flush().await;

        result
    }

    /// Extract `code` from the redirect request line, checking `state` and any
    /// `error` the provider returned.
    fn parse_redirect(request: &str, expected_state: &str) -> Result<String, String> {
        let path = request
            .split_whitespace()
            .nth(1)
            .ok_or("malformed sign-in redirect")?;
        let query = path.split_once('?').map(|(_, q)| q).unwrap_or("");

        let mut code = None;
        let mut state = None;
        let mut error = None;
        for (key, value) in url_query_pairs(query) {
            match key.as_str() {
                "code" => code = Some(value),
                "state" => state = Some(value),
                "error" => error = Some(value),
                _ => {}
            }
        }

        if let Some(error) = error {
            return Err(format!("Google sign-in was denied: {error}"));
        }
        if state.as_deref() != Some(expected_state) {
            return Err("sign-in state mismatch — please try again".to_string());
        }
        code.filter(|c| !c.is_empty())
            .ok_or_else(|| "no authorization code returned by Google".to_string())
    }

    // ── helpers ─────────────────────────────────────────────────────────────

    /// Base64url-encoded random bytes, used for the PKCE verifier and `state`.
    fn random_token(bytes: usize) -> String {
        let mut buf = vec![0u8; bytes];
        getrandom::getrandom(&mut buf).expect("system RNG unavailable");
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(buf)
    }

    /// PKCE S256 challenge: `base64url(sha256(ascii(verifier)))`.
    fn code_challenge(verifier: &str) -> String {
        let digest = Sha256::digest(verifier.as_bytes());
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest)
    }

    /// Minimal `application/x-www-form-urlencoded` query parser (`+` → space,
    /// `%XX` decoded). Enough for an OAuth redirect query string.
    fn url_query_pairs(query: &str) -> Vec<(String, String)> {
        query
            .split('&')
            .filter(|p| !p.is_empty())
            .map(|pair| {
                let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
                (percent_decode(k), percent_decode(v))
            })
            .collect()
    }

    fn percent_decode(s: &str) -> String {
        let s = s.replace('+', " ");
        let bytes = s.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' && i + 2 < bytes.len() {
                if let Ok(byte) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                    out.push(byte);
                    i += 3;
                    continue;
                }
            }
            out.push(bytes[i]);
            i += 1;
        }
        String::from_utf8_lossy(&out).into_owned()
    }

    /// Launch the system browser at `url`.
    ///
    /// Desktop platforms hand off to the OS default browser. On mobile this
    /// still needs platform wiring (Android `Intent.ACTION_VIEW` / Chrome Custom
    /// Tabs, iOS `UIApplication.open` / `ASWebAuthenticationSession`), so for now
    /// it reports failure and the caller falls back to the manual link (plan B).
    #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
    fn open_browser(url: &str) -> Result<(), String> {
        open::that(url).map_err(|e| format!("couldn't open the browser: {e}"))
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    fn open_browser(_url: &str) -> Result<(), String> {
        // Mobile: rely on the manual fallback link until native browser launch
        // is wired up.
        Err("automatic browser launch not available on this platform".to_string())
    }
}
