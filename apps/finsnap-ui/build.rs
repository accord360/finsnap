//! Bridges a local `.env` file into compile-time environment variables.
//!
//! Cargo and `option_env!` don't read `.env` on their own, so this build script
//! parses `apps/finsnap-ui/.env` and re-emits a *allowlisted* subset of entries
//! as `cargo:rustc-env`, making them visible to `option_env!(...)` in the crate
//! (e.g. the Google OAuth client ID used by `oauth.rs`). Cargo rebuilds when
//! `.env` changes. Missing `.env` is fine — the vars just resolve to `None`.
//!
//! ## Security
//!
//! Only **public** identifiers are ever forwarded — never secrets. Anything
//! whose name looks secret-like (`*SECRET*`, `*PASSWORD*`, `*TOKEN*`, `*KEY*`,
//! `*PRIVATE*`) triggers a build failure, so a contributor can't accidentally
//! bake `GOOGLE_DESKTOP_CLIENT_SECRET` into the wasm/desktop bundle (where it
//! would be trivially extractable). Vars not in [`ALLOWED`] are silently skipped.

use std::fs;

/// The only env vars permitted to reach the compiled client.
const ALLOWED: &[&str] = &[
    "GOOGLE_CLIENT_ID",
    "GOOGLE_DESKTOP_CLIENT_ID",
    "FACEBOOK_APP_ID",
    "FINSNAP_API_BASE",
];

/// True for any var name that looks like a secret and must never ship client-side.
fn looks_secret(key: &str) -> bool {
    let k = key.to_uppercase();
    k.contains("SECRET")
        || k.contains("PASSWORD")
        || k.contains("TOKEN")
        || k.contains("PRIVATE")
        // `KEY` is noisy (e.g. a var named "MONKEY") but, since the only vars
        // we forward are in the explicit allowlist above, this guard is a
        // fail-safe tripwire rather than the primary control — false positives
        // are fine because a real secret would abort the build anyway.
        || k.contains("KEY")
}

fn main() {
    // Re-run whenever the file appears/changes (path is relative to this crate).
    println!("cargo:rerun-if-changed=.env");

    let Ok(contents) = fs::read_to_string(".env") else {
        return;
    };

    for line in contents.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // `export KEY=VALUE` is tolerated for shell compatibility.
        let line = line.strip_prefix("export ").unwrap_or(line);
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        // Strip matching surrounding quotes if present.
        let value = value.trim();
        let value = value
            .strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .or_else(|| value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')))
            .unwrap_or(value);

        if key.is_empty() || value.is_empty() {
            continue;
        }

        if looks_secret(key) {
            panic!(
                "build.rs: refusing to bake secret-looking env var '{key}' into the client \
                 bundle. Client code must never receive secrets — keep them in the API. \
                 If '{key}' is genuinely public, rename it so it does not match \
                 *SECRET*/*PASSWORD*/*TOKEN*/*KEY*/*PRIVATE*."
            );
        }

        if ALLOWED.contains(&key) {
            println!("cargo:rustc-env={key}={value}");
        }
        // Non-allowlisted, non-secret vars are ignored on purpose.
    }
}
