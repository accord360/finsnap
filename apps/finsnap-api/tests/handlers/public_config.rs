use finsnap_api::handlers::public_config::{build_public_config, optional_identifier};
use serde_json::json;

#[test]
fn empty_identifiers_disable_a_provider() {
    assert_eq!(optional_identifier(""), None);
    assert_eq!(optional_identifier("   "), None);
    assert_eq!(optional_identifier(" client-id "), Some("client-id".into()));
}

#[test]
fn public_config_has_platform_specific_providers() {
    let config = build_public_config(
        "qa",
        "https://finsnap.example",
        "https://api.finsnap.example",
        " google-web ",
        "",
        " facebook-app ",
    );

    assert_eq!(
        serde_json::to_value(config).unwrap(),
        json!({
            "environment": "qa",
            "public_app_url": "https://finsnap.example",
            "public_api_url": "https://api.finsnap.example",
            "oauth": {
                "web": { "google": "google-web", "facebook": "facebook-app" },
                "native": { "google": null, "facebook": "facebook-app" }
            }
        })
    );
}
