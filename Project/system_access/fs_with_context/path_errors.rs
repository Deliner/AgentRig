use std::{
    fmt, io,
    path::{Path, PathBuf},
};

pub type Result<T> = std::result::Result<T, Error>;

const NO_FILE: [io::ErrorKind; 4] = [
    io::ErrorKind::NotFound,
    io::ErrorKind::NotADirectory,
    io::ErrorKind::IsADirectory,
    io::ErrorKind::InvalidFilename,
];

// DECISION: D290
#[derive(Debug)]
pub struct Error {
    action: &'static str,
    path: PathBuf,
    source: io::Error,
}

impl Error {
    pub fn kind(&self) -> io::ErrorKind {
        self.source.kind()
    }
    fn names_no_file(&self) -> bool {
        let looped = self.source.raw_os_error() == Some(libc::ELOOP);
        looped || NO_FILE.contains(&self.kind())
    }
    pub fn missing(&self) -> bool {
        // DECISION: D156 variant-equality
        self.source.kind() == io::ErrorKind::NotFound
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{action} {path}",
            action = self.action,
            path = self.path.display()
        )
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}

pub fn present<T>(result: Result<T>) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) => {
            let kind = error.kind();
            // DECISION: D156 variant-equality
            let absent = matches!(kind, io::ErrorKind::NotFound | io::ErrorKind::NotADirectory);
            if absent { Ok(None) } else { Err(error) }
        }
    }
}

pub fn file<T>(result: Result<T>) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.names_no_file() => Ok(None),
        Err(error) => Err(error),
    }
}

pub(super) fn at<T>(action: &'static str, path: &Path, result: io::Result<T>) -> Result<T> {
    result.map_err(|source| Error {
        action,
        path: path.into(),
        source,
    })
}
