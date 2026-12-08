pub mod config;
pub mod diagnostics;
pub mod engine;
pub mod lists;
pub mod profiles;
pub mod update;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
