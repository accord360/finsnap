use finsnap_api::router::parse_cors_origins;

#[test]
fn cors_origins_are_trimmed_and_empty_entries_are_ignored() {
    let origins = parse_cors_origins(" https://app.example.com, ,https://admin.example.com/path ");
    let values: Vec<_> = origins
        .iter()
        .map(|origin| origin.to_str().unwrap())
        .collect();

    assert_eq!(
        values,
        ["https://app.example.com", "https://admin.example.com/path"]
    );
}

#[test]
fn invalid_header_values_are_ignored() {
    let origins = parse_cors_origins("https://good.example,https://bad.example\nInjected: true");
    assert_eq!(origins.len(), 1);
    assert_eq!(origins[0], "https://good.example");
}
