//! Error type for the crate.

use thiserror::Error;

/// Everything that can go wrong while turning Markdown into a PDF.
#[derive(Debug, Error)]
pub enum Error {
    /// Filesystem failure carrying the offending path.
    #[error("io error on {path}: {source}")]
    Io {
        /// Path that failed.
        path: String,
        /// Underlying error.
        #[source]
        source: std::io::Error,
    },
    /// The font file could not be parsed.
    #[error("font error: {0}")]
    Font(String),
    /// Shaping failed.
    #[error("shaping error: {0}")]
    Shape(String),
}

/// Convenience alias.
pub type Result<T> = std::result::Result<T, Error>;

/// Build an [`Error::Io`] from a path and an io error.
pub fn io(path: impl AsRef<std::path::Path>, source: std::io::Error) -> Error {
    Error::Io {
        path: path.as_ref().display().to_string(),
        source,
    }
}
