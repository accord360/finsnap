use finsnap_api::{
    error::AppError,
    handlers::auth::{
        DUMMY_BCRYPT_HASH, generate_otp, normalized_email, validate_password, validated_name,
    },
};

#[test]
fn dummy_bcrypt_hash_is_valid_and_never_matches() {
    assert!(!bcrypt::verify("any-password", DUMMY_BCRYPT_HASH).unwrap());
    assert!(!bcrypt::verify("a-different-guess", DUMMY_BCRYPT_HASH).unwrap());
}

#[test]
fn generated_otp_is_always_six_ascii_digits() {
    for _ in 0..1_000 {
        let otp = generate_otp();
        assert_eq!(otp.len(), 6);
        assert!(otp.bytes().all(|byte| byte.is_ascii_digit()));
    }
}

#[test]
fn auth_inputs_are_normalized_and_validated() {
    assert_eq!(validated_name("  Akshay  ").unwrap(), "Akshay");
    assert!(matches!(
        validated_name("   "),
        Err(AppError::BadRequest(_))
    ));
    assert_eq!(
        normalized_email("  USER@Example.COM ").unwrap(),
        "user@example.com"
    );
    assert!(matches!(
        normalized_email("not-an-email"),
        Err(AppError::BadRequest(_))
    ));
    assert!(validate_password("123456").is_ok());
    assert!(matches!(
        validate_password("12345"),
        Err(AppError::BadRequest(_))
    ));
}
