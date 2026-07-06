//! Bridges a local `.env` file into compile-time environment variables.
//!
//! Cargo and `option_env!` don't read `.env` on their own, so this build script
//! parses `apps/splitwise-ui/.env` and re-emits each entry as `cargo:rustc-env`,
//! which makes it visible to `option_env!(...)` in the crate (e.g. the Google
//! OAuth client ID/secret used by `oauth.rs`). Cargo rebuilds when `.env`
//! changes. Missing `.env` is fine — the vars just resolve to `None`.

use std::fs;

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

        if !key.is_empty() {
            println!("cargo:rustc-env={key}={value}");
        }
    }
}
