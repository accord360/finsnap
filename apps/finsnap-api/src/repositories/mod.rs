// Repositories are plain async functions that take a &PgPool and return Results.
// This is equivalent to Go's repository pattern:
//   type UserRepo struct { db *pgxpool.Pool }
//   func (r *UserRepo) Create(ctx context.Context, ...) (User, error)
//
// In Rust we skip the struct receiver and pass &PgPool directly — same semantics,
// less indirection for a project of this size.
pub mod expense_repo;
pub mod expense_tag_repo;
pub mod group_expense_tag_repo;
pub mod group_repo;
pub mod payment_repo;
pub mod preferences_repo;
pub mod settlement_repo;
pub mod user_repo;
