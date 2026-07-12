// In Go you'd have one file per package; in Rust each folder is a module.
// `mod.rs` is the module entry point — it declares which submodules exist.
pub mod expense;
pub mod group;
pub mod payment;
pub mod preferences;
pub mod settlement;
pub mod user;
