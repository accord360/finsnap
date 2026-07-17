use std::collections::HashMap;

use finsnap_api::email::{SmtpConfig, send_otp};

fn config(values: &[(&str, &str)]) -> Option<SmtpConfig> {
    let values: HashMap<_, _> = values
        .iter()
        .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
        .collect();
    SmtpConfig::from_lookup(|key| values.get(key).cloned())
}

#[test]
fn smtp_requires_host_username_and_password() {
    assert!(config(&[]).is_none());
    assert!(config(&[("SMTP_HOST", "smtp.example.com")]).is_none());
    assert!(
        config(&[
            ("SMTP_HOST", "smtp.example.com"),
            ("SMTP_USERNAME", "mailer"),
        ])
        .is_none()
    );
}

#[test]
fn smtp_uses_safe_defaults_for_invalid_optional_values() {
    let config = config(&[
        ("SMTP_HOST", "smtp.example.com"),
        ("SMTP_USERNAME", "mailer@example.com"),
        ("SMTP_PASSWORD", "password"),
        ("SMTP_PORT", "not-a-port"),
    ])
    .expect("required values are present");

    assert_eq!(config.port, 587);
    assert_eq!(config.from_email, "mailer@example.com");
    assert_eq!(config.from_name, "FinSnap");
}

#[test]
fn smtp_accepts_custom_sender_and_port() {
    let config = config(&[
        ("SMTP_HOST", "smtp.example.com"),
        ("SMTP_USERNAME", "mailer"),
        ("SMTP_PASSWORD", "password"),
        ("SMTP_PORT", "465"),
        ("SMTP_FROM", "hello@finsnap.example"),
        ("SMTP_FROM_NAME", "FinSnap Test"),
    ])
    .expect("required values are present");

    assert_eq!(config.host, "smtp.example.com");
    assert_eq!(config.port, 465);
    assert_eq!(config.username, "mailer");
    assert_eq!(config.password, "password");
    assert_eq!(config.from_email, "hello@finsnap.example");
    assert_eq!(config.from_name, "FinSnap Test");
}

#[tokio::test]
async fn missing_smtp_is_a_supported_development_mode() {
    assert!(send_otp(&None, "user@example.com", "123456").await.is_ok());
}
