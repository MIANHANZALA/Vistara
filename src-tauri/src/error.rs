use thiserror::Error;

#[derive(Debug, Error)]
pub enum VistaraError {
    #[error("Database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Network error: {0}")]
    Network(#[from] reqwest::Error),

    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("Image processing error: {0}")]
    Image(#[from] image::ImageError),

    #[error("Invalid input: {0}")]
    Validation(String),

    #[error("Security violation: {0}")]
    Security(String),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Platform error: {0}")]
    Platform(String),

    #[error("Download cancelled")]
    Cancelled,
}

pub type VistaraResult<T> = Result<T, VistaraError>;

impl From<VistaraError> for String {
    fn from(err: VistaraError) -> Self {
        err.to_string()
    }
}
