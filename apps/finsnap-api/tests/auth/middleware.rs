use axum::{
    extract::FromRequestParts,
    http::{HeaderMap, HeaderValue, Request, header::AUTHORIZATION},
};
use finsnap_api::{
    auth::middleware::{AuthUser, bearer_token},
    error::AppError,
};
use uuid::Uuid;

#[test]
fn bearer_token_accepts_a_non_empty_bearer_value() {
    let mut headers = HeaderMap::new();
    headers.insert(AUTHORIZATION, HeaderValue::from_static("Bearer signed.jwt"));
    assert_eq!(bearer_token(&headers).expect("valid header"), "signed.jwt");
}

#[test]
fn bearer_token_rejects_missing_malformed_and_empty_values() {
    let mut headers = HeaderMap::new();
    assert!(matches!(
        bearer_token(&headers),
        Err(AppError::Unauthorized(_))
    ));

    headers.insert(AUTHORIZATION, HeaderValue::from_static("Basic credentials"));
    assert!(matches!(
        bearer_token(&headers),
        Err(AppError::Unauthorized(_))
    ));

    headers.insert(AUTHORIZATION, HeaderValue::from_static("Bearer "));
    assert!(matches!(
        bearer_token(&headers),
        Err(AppError::Unauthorized(_))
    ));
}

#[tokio::test]
async fn auth_user_extracts_the_middleware_extension() {
    let expected = AuthUser(Uuid::new_v4());
    let (mut parts, _) = Request::new(()).into_parts();
    parts.extensions.insert(expected);

    let actual = AuthUser::from_request_parts(&mut parts, &())
        .await
        .expect("extension should be extracted");
    assert_eq!(actual.0, expected.0);
}

#[tokio::test]
async fn auth_user_rejects_requests_without_the_extension() {
    let (mut parts, _) = Request::new(()).into_parts();
    let result = AuthUser::from_request_parts(&mut parts, &()).await;
    assert!(matches!(result, Err(AppError::Unauthorized(_))));
}
