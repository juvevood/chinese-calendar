use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("database error: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("network error: {0}")]
    Http(#[from] ureq::Error),
    #[error("ics parse error: {0}")]
    Ics(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("config error: {0}")]
    Config(String),
    #[error("invalid date: {0}")]
    InvalidDate(String),
    #[error("eframe error: {0}")]
    Eframe(String),
}

impl From<eframe::Error> for AppError {
    fn from(e: eframe::Error) -> Self {
        AppError::Eframe(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, AppError>;