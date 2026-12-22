use std::{io, path::PathBuf};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum FgextError {
    #[error("unsupported archive format: {0}")]
    UnsupportedArchive(PathBuf),
    #[error("no Windows installer (.exe) was found in the archive")]
    InstallerNotFound,
    #[error("no likely game executable was found under {0}")]
    GameExecutableNotFound(PathBuf),
    #[error("command `{program}` failed with exit code {code:?}: {stderr}")]
    CommandFailed {
        program: String,
        code: Option<i32>,
        stderr: String,
    },
    #[error("invalid archive path: {0}")]
    InvalidArchivePath(String),
    #[error("I/O error while handling {path}: {source}")]
    Io { path: PathBuf, source: io::Error },
}

pub fn io_at(path: impl Into<PathBuf>, source: io::Error) -> FgextError {
    FgextError::Io {
        path: path.into(),
        source,
    }
}
