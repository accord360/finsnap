use sqlx::postgres::PgPoolOptions;

#[tokio::main]
async fn main() {
    // Release builds must get DATABASE_URL from the real environment (e.g. the
    // container's env); only load a local `.env` in debug or when explicitly
    // opted in. See `main.rs` for the rationale.
    if cfg!(debug_assertions) || std::env::var("LOAD_DOTENV").as_deref() == Ok("1") {
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        dotenvy::from_path(format!("{manifest_dir}/.env")).ok();
    }

    let database_url = std::env::var("DATABASE_URL").expect("DATABASE_URL must be set");
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(&database_url)
        .await
        .expect("failed to connect to database");

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .expect("failed to run migrations");

    println!("database migrations applied");
}
