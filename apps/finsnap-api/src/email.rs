//! Outbound email via SMTP (mail-send). Used to deliver the one-time codes for
//! password setup and password reset.
//!
//! SMTP is optional: if the `SMTP_*` env vars are not set, [`SmtpConfig::from_env`]
//! returns `None` and [`send_otp`] falls back to logging the code (dev only), so
//! the auth flows remain testable without a mail provider.

use crate::error::{AppError, AppResult};
use mail_send::SmtpClientBuilder;
use mail_send::mail_builder::MessageBuilder;

/// SMTP connection + sender identity, read from the environment at startup.
#[derive(Clone)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub username: String,
    pub password: String,
    pub from_email: String,
    pub from_name: String,
}

impl SmtpConfig {
    /// Build from `SMTP_HOST`, `SMTP_PORT`, `SMTP_USERNAME`, `SMTP_PASSWORD`,
    /// `SMTP_FROM`, `SMTP_FROM_NAME`. Returns `None` if the required vars are
    /// missing so the app can run without email in development.
    pub fn from_env() -> Option<Self> {
        let host = std::env::var("SMTP_HOST").ok().filter(|s| !s.is_empty())?;
        let username = std::env::var("SMTP_USERNAME")
            .ok()
            .filter(|s| !s.is_empty())?;
        let password = std::env::var("SMTP_PASSWORD")
            .ok()
            .filter(|s| !s.is_empty())?;
        let port = std::env::var("SMTP_PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(587);
        let from_email = std::env::var("SMTP_FROM")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| username.clone());
        let from_name = std::env::var("SMTP_FROM_NAME")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "FinSnap".to_string());
        Some(SmtpConfig {
            host,
            port,
            username,
            password,
            from_email,
            from_name,
        })
    }
}

/// Send a verification code to `to`. When SMTP isn't configured, logs the code
/// instead of failing (dev fallback). A configured-but-failing send surfaces as
/// an internal error so the caller knows delivery didn't happen.
pub async fn send_otp(smtp: &Option<SmtpConfig>, to: &str, otp: &str) -> AppResult<()> {
    let Some(cfg) = smtp else {
        // Dev fallback: print the code to the console so flows are testable
        // without a mail provider. In release builds we must NOT log the OTP
        // value — tracing is exported to OTLP/Jaeger, where the code would be
        // recoverable for its entire validity window by anyone with trace
        // access. Production requires a configured SMTP server instead.
        #[cfg(debug_assertions)]
        tracing::warn!(
            email = to,
            otp,
            "SMTP not configured; logging OTP instead of emailing (dev only)"
        );
        #[cfg(not(debug_assertions))]
        tracing::warn!(
            email = to,
            "SMTP not configured; OTP not delivered — production requires SMTP"
        );
        return Ok(());
    };

    let message = MessageBuilder::new()
        .from((cfg.from_name.as_str(), cfg.from_email.as_str()))
        .to(to)
        .subject("Your verification code")
        .text_body(format!(
            "Your verification code is {otp}.\n\nIt expires in 10 minutes. \
             If you didn't request this, you can ignore this email."
        ));

    // Port 465 uses implicit TLS; 587 (and others) use STARTTLS.
    let implicit_tls = cfg.port == 465;

    SmtpClientBuilder::new(cfg.host.as_str(), cfg.port)
        .implicit_tls(implicit_tls)
        .credentials((cfg.username.as_str(), cfg.password.as_str()))
        .connect()
        .await
        .map_err(|e| AppError::Internal(format!("smtp connect failed: {e}")))?
        .send(message)
        .await
        .map_err(|e| AppError::Internal(format!("smtp send failed: {e}")))?;

    tracing::info!(email = to, "verification code emailed");
    Ok(())
}
