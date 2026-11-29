//! Shared data types, database access, pack format and signing.

pub mod crypto;
pub mod db;
pub mod pack;
pub mod types;

pub use types::*;

/// Shown on first run and in every result screen. Required by the spec.
pub const APP_NOTICE: &str =
    "Demonstration software. Not a medical device. Do not use for health decisions.";

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("zip error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("crypto error: {0}")]
    Crypto(String),
    #[error("pack rejected: {0}")]
    Pack(String),
}

pub type Result<T> = std::result::Result<T, CoreError>;
