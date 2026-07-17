use axum::{body::to_bytes, response::IntoResponse};
use finsnap_api::error::AppError;
use serde_json::{Value, json};

async fn response_parts(error: AppError) -> (axum::http::StatusCode, Value) {
    let response = error.into_response();
    let status = response.status();
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("error response body should be readable");
    let body = serde_json::from_slice(&body).expect("error response should be JSON");
    (status, body)
}

#[tokio::test]
async fn client_errors_preserve_their_safe_messages() {
    let cases = [
        (
            AppError::NotFound("missing expense".into()),
            axum::http::StatusCode::NOT_FOUND,
            "missing expense",
        ),
        (
            AppError::BadRequest("invalid amount".into()),
            axum::http::StatusCode::BAD_REQUEST,
            "invalid amount",
        ),
        (
            AppError::Unauthorized("invalid token".into()),
            axum::http::StatusCode::UNAUTHORIZED,
            "invalid token",
        ),
        (
            AppError::Forbidden("not a member".into()),
            axum::http::StatusCode::FORBIDDEN,
            "not a member",
        ),
    ];

    for (error, expected_status, expected_message) in cases {
        let (status, body) = response_parts(error).await;
        assert_eq!(status, expected_status);
        assert_eq!(body, json!({ "error": expected_message }));
    }
}

#[tokio::test]
async fn server_details_are_not_exposed() {
    for error in [
        AppError::Internal("smtp password leaked".into()),
        AppError::from(sqlx::Error::RowNotFound),
    ] {
        let (status, body) = response_parts(error).await;
        assert_eq!(status, axum::http::StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body, json!({ "error": "internal server error" }));
    }
}
