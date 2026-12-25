use super::profile::denials;
use toml::Value;

// DECISION: D159
const TARGETS: [&str; 3] = ["--bins", "--examples", "--message-format=json"];

#[derive(Clone, Copy)]
pub(super) enum Features {
    Default,
    All,
}
impl Features {
    fn argument(self) -> Option<&'static str> {
        match self {
            Self::Default => None,
            Self::All => Some("--all-features"),
        }
    }
}

// DECISION: D182
// DECISION: D239
pub(super) struct Invocation<'a> {
    pub manifest: &'a str,
    pub settings: &'a str,
    pub library: bool,
}
impl Invocation<'_> {
    pub fn argv(&self, features: Features) -> Vec<String> {
        let settings = format!("CLIPPY_CONF_DIR={}", self.settings);
        let program = ["env", "RUSTC_WRAPPER=", settings.as_str()];
        let command = ["cargo-clippy", "clippy", "--workspace"];
        let selected = program
            .into_iter()
            .chain(command)
            .chain(["--manifest-path", self.manifest])
            .chain(features.argument())
            .chain(self.library.then_some("--lib"))
            .chain(TARGETS)
            .map(String::from);
        let fixed = fixed("CLIPPY_ARGS", "")
            .into_iter()
            .chain(fixed("CLIPPY_CONF_DIR", self.settings));
        let compiler = std::iter::once("--".to_owned()).chain(denials());
        selected.chain(fixed).chain(compiler).collect()
    }
}

fn fixed(variable: &'static str, value: &str) -> [String; 4] {
    let value = Value::from(value);
    [
        "--config".to_owned(),
        format!("env.{variable}.value={value}"),
        "--config".to_owned(),
        format!("env.{variable}.force=false"),
    ]
}
