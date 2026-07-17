use chrono::Utc;
use finsnap_api::auth::jwt::{Claims, decode_token, encode_token};
use jsonwebtoken::{EncodingKey, Header, encode};
use uuid::Uuid;

const SECRET: &str = "test-secret";

#[test]
fn encode_decode_round_trip() {
    let user_id = Uuid::new_v4();
    let token = encode_token(user_id, SECRET).expect("encode failed");
    assert_eq!(
        decode_token(&token, SECRET).expect("decode failed"),
        user_id
    );
}

#[test]
fn decode_rejects_wrong_secret_and_garbage() {
    let token = encode_token(Uuid::new_v4(), SECRET).expect("encode failed");
    assert!(decode_token(&token, "different-secret").is_err());
    assert!(decode_token("not.a.jwt", SECRET).is_err());
}

#[test]
fn decode_rejects_expired_token() {
    let now = Utc::now().timestamp();
    let claims = Claims {
        sub: Uuid::new_v4().to_string(),
        iat: (now - 10_000) as usize,
        exp: (now - 5_000) as usize,
    };
    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(SECRET.as_bytes()),
    )
    .expect("encode failed");

    assert!(decode_token(&token, SECRET).is_err());
}
