use crate::change_delivery;
use crate::settings_model::project_model::Context;
use crate::structural_lint::reporting::{self, Format};
use crate::structural_lint::rule_evaluation::{Location, Mode};
use crate::system_access::console;
use crate::system_access::fs_with_context as fs;
use anyhow::Result;

pub fn config_check(context: &Context) -> Result<i32> {
    let lint = if context.config.capabilities.lint {
        let config = fs::relative(&context.root, &context.config.paths.lint)?;
        reporting::run(
            Location {
                root: &context.root,
                config: &config,
            },
            &context.caller,
            Format::Json,
            Mode::ConfigCheck,
        )?
    } else {
        0
    };
    let refused = !change_delivery::checks_select(context, None)?;
    let linted = lint == 0;
    let code = if linted { i32::from(refused) } else { lint };
    let valid = code == 0;
    if valid {
        console::stdout(format!(
            "Scaffold configuration is valid (runtime {})",
            crate::settings_model::project_model::VERSION
        ));
    }
    Ok(code)
}
