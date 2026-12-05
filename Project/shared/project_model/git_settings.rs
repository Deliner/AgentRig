use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Git {
    pub base: String,
    pub prefix: String,
    // DECISION: D179
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote: Option<String>,
    // DECISION: D213
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin: Option<String>,
    // DECISION: D218
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub install: Option<String>,
    // DECISION: D233
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keep: Vec<String>,
}

impl Default for Git {
    fn default() -> Self {
        Self {
            base: "main".into(),
            prefix: "feature/".into(),
            remote: None,
            pin: None,
            install: None,
            keep: Vec::new(),
        }
    }
}
