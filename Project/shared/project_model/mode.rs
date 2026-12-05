// DECISION: D246
// DECISION: D261
use serde::{Deserialize, Serialize};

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
                "mode master, which the user switched on: what waits for `just approve` in slave commits without it, except the mode and standards files, weakened lint settings and new lint exceptions, and propose-pin installs and pins a gated HEAD itself"
            }
            Self::Slave => {
                "mode slave: every change of protected files, new lint exception and pin waits for the user's `just approve`"
            }
        }
    }
}
