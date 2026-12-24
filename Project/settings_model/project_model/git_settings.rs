use serde::{Deserialize, Deserializer, Serialize};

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
    // DECISION: D287
    #[serde(
        default,
        deserialize_with = "directories_as_paths",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub keep: Vec<String>,
}

fn directories_as_paths<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<String>, D::Error> {
    let patterns = Vec::<String>::deserialize(deserializer)?;
    Ok(patterns
        .iter()
        .map(|pattern| pattern.trim_end_matches('/').to_owned())
        .collect())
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
