// DTOs (Data Transfer Objects) are the shapes of HTTP request/response bodies.
// Keeping them separate from DB models means you can change your schema
// without breaking your API contract — same principle as Go's request/response structs.
pub mod expense;
pub mod expense_tag;
pub mod group;
pub mod payment;
pub mod preferences;
pub mod settlement;
pub mod user;
