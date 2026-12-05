// DECISION: D246
use crate::shared::atomic_files::{load_json, save_json_creating_parent};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub(super) const RECORD: &str = "mode";

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Master,
    Slave,
}

impl Mode {
    pub fn described(self) -> &'static str {
        match self {
            Self::Master => {
                "mode master, which the user switched on: what waits for `just approve` in slave commits without it, except the mode and standards files, and propose-pin installs and pins a gated HEAD itself"
            }
            Self::Slave => {
                "mode slave: every change of protected files, new lint exception and pin waits for the user's `just approve`"
            }
        }
    }
}

pub(super) fn read(record: &Path) -> Result<Mode> {
    Ok(load_json(record)?.unwrap_or(Mode::Slave))
}
pub(super) fn write(record: &Path, mode: Mode) -> Result<()> {
    save_json_creating_parent(record, &mode)
}
