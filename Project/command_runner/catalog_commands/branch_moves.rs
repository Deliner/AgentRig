// DECISION: D285
use crate::settings_model::project_model::{Access, Flag};
use anyhow::{Result, bail};

const COPY_OR_RENAME: [&str; 6] = ["-m", "-M", "--move", "-c", "-C", "--copy"];

pub(super) fn refused(name: &str, access: Access, argv: &[String]) -> Result<()> {
    let [program, subcommand, arguments @ ..] = argv else {
        return Ok(());
    };
    let unrelated = access.read_only() || program != "git" || subcommand != "branch";
    if unrelated {
        return Ok(());
    }
    for flag in COPY_OR_RENAME {
        let flag = Flag::try_from(String::from(flag))?;
        if let Some(argument) = arguments.iter().find(|argument| flag.denies(argument)) {
            bail!(
                "{name} does not run git branch with {argument}: Git copies or renames a branch without asking the base guard"
            );
        }
    }
    Ok(())
}
