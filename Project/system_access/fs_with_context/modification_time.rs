use super::path_errors::{Result, at};
use serde::{Deserialize, Serialize};
use std::{fs::OpenOptions, path::Path, time::SystemTime};

#[derive(Clone, Copy, Deserialize, PartialEq, PartialOrd, Serialize)]
pub struct Modified(SystemTime);
impl Modified {
    pub fn now() -> Self {
        Self(SystemTime::now())
    }
}

pub fn set_modified(path: impl AsRef<Path>, modified: Modified) -> Result<()> {
    let opened = OpenOptions::new().write(true).open(&path);
    let file = at("open", path.as_ref(), opened)?;
    at(
        "set the modification time of",
        path.as_ref(),
        file.set_modified(modified.0),
    )
}
