use finsnap_api::{error::AppError, handlers::expense_tags::validated_name};

#[test]
fn personal_tag_name_is_trimmed_and_unicode_aware() {
    assert_eq!(validated_name("  Lunch  ").unwrap(), "Lunch");
    let max = "界".repeat(32);
    assert_eq!(validated_name(&max).unwrap(), max);
}

#[test]
fn personal_tag_name_rejects_blank_and_overlong_values() {
    assert!(matches!(
        validated_name("   "),
        Err(AppError::BadRequest(_))
    ));
    assert!(matches!(
        validated_name(&"a".repeat(33)),
        Err(AppError::BadRequest(_))
    ));
}
