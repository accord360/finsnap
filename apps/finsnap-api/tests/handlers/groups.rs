use finsnap_api::{
    error::AppError,
    handlers::groups::{normalized_image_url, validated_name},
};

#[test]
fn group_name_is_trimmed_and_unicode_aware() {
    assert_eq!(validated_name("  Trip  ".into()).unwrap(), "Trip");
    let max = "界".repeat(100);
    assert_eq!(validated_name(max.clone()).unwrap(), max);
}

#[test]
fn group_name_rejects_blank_and_overlong_values() {
    assert!(matches!(
        validated_name("   ".into()),
        Err(AppError::BadRequest(_))
    ));
    assert!(matches!(
        validated_name("a".repeat(101)),
        Err(AppError::BadRequest(_))
    ));
}

#[test]
fn image_url_normalizes_supported_values() {
    assert_eq!(normalized_image_url(None).unwrap(), None);
    assert_eq!(normalized_image_url(Some("  ".into())).unwrap(), None);
    assert_eq!(
        normalized_image_url(Some(" https://cdn.example.com/group.png ".into())).unwrap(),
        Some("https://cdn.example.com/group.png".into())
    );
    assert_eq!(
        normalized_image_url(Some("http://localhost:3000/group.png".into())).unwrap(),
        Some("http://localhost:3000/group.png".into())
    );
}

#[test]
fn image_url_rejects_insecure_remote_and_overlong_values() {
    assert!(matches!(
        normalized_image_url(Some("http://example.com/group.png".into())),
        Err(AppError::BadRequest(_))
    ));
    let overlong = format!("https://example.com/{}", "a".repeat(2_050));
    assert!(matches!(
        normalized_image_url(Some(overlong)),
        Err(AppError::BadRequest(_))
    ));
}
