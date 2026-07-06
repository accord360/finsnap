// ── sqlx query patterns ───────────────────────────────────────────────────────
//
// sqlx has two styles:
//
//   1. query_as::<_, T>(sql).bind(val).fetch_one(pool)
//      Runtime — no DB needed to compile. Like Go's db.QueryRowContext + manual scan.
//
//   2. query_as!(T, sql, val)  ← macro with compile-time SQL checking!
//      Requires DATABASE_URL at compile time (or an `.sqlx` cache file).
//      This is sqlx's killer feature vs Go — it verifies SQL and column types at compile time.
//
// We use style 1 here so the project compiles without a running DB.
// Once your DB is set up, `cargo sqlx prepare` generates the cache and you can
// switch to style 2 for full type safety.

use sqlx::PgPool;
use uuid::Uuid;

use crate::models::user::User;

pub async fn create(pool: &PgPool, name: String, email: String) -> Result<User, sqlx::Error> {
    sqlx::query_as::<_, User>("INSERT INTO users (name, email) VALUES ($1, $2) RETURNING *")
        .bind(name)
        .bind(email)
        .fetch_one(pool)
        .await
}

pub async fn find_by_email(pool: &PgPool, email: &str) -> Result<Option<User>, sqlx::Error> {
    sqlx::query_as::<_, User>("SELECT * FROM users WHERE lower(email) = lower($1)")
        .bind(email)
        .fetch_optional(pool)
        .await
}

pub async fn find_all(pool: &PgPool) -> Result<Vec<User>, sqlx::Error> {
    sqlx::query_as::<_, User>("SELECT * FROM users ORDER BY created_at DESC")
        .fetch_all(pool)
        .await
}

// Returns Option<User> — None when the row doesn't exist, instead of an error.
// In Go: err == pgx.ErrNoRows → return nil, nil
// In Rust: fetch_optional returns Ok(None) automatically
pub async fn find_by_id(pool: &PgPool, id: Uuid) -> Result<Option<User>, sqlx::Error> {
    sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await
}
