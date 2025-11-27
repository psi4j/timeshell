//! Error types for timeshell CLI.

use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("Failed to parse datetime: {0}")]
    DateTimeParse(String),

    #[error("Not inside a timeshell session")]
    NotInSession,

    #[error("Failed to create session: {0}")]
    SessionCreate(String),

    #[error("Failed to spawn shell: {0}")]
    ShellSpawn(#[from] std::io::Error),

    #[error("Invalid shared memory state")]
    InvalidState,

    #[error("Environment variable error: {0}")]
    EnvVar(#[from] std::env::VarError),

    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<clap::Error> for Error {
    fn from(err: clap::Error) -> Self {
        Error::Other(err.to_string())
    }
}
