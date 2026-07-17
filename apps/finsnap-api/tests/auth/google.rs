use finsnap_api::{auth::google::exchange_code, error::AppError};

#[tokio::test]
async fn code_exchange_requires_server_side_client_credentials() {
    let missing_id = exchange_code("code", "verifier", "http://localhost", "", "secret").await;
    assert!(matches!(missing_id, Err(AppError::BadRequest(_))));

    let missing_secret = exchange_code("code", "verifier", "http://localhost", "client", "").await;
    assert!(matches!(missing_secret, Err(AppError::BadRequest(_))));
}
