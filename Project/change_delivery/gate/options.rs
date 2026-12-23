use anyhow::{Result, ensure};

#[derive(Clone, Copy)]
pub enum Source<'a> {
    Worktree,
    Index,
    Revision(&'a str),
    Branch { base: &'a str },
}
impl Source<'_> {
    pub fn staged(self) -> bool {
        match self {
            Self::Index => true,
            Self::Worktree | Self::Revision(_) | Self::Branch { .. } => false,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Options<'a> {
    pub source: Source<'a>,
    pub only: Option<&'a str>,
}

pub fn arguments(args: &[String]) -> Result<Options<'_>> {
    let mut staged = false;
    let mut only = None;
    let mut revision = None;
    let mut values = args.iter();
    while let Some(value) = values.next() {
        match value.as_str() {
            "--staged" => {
                ensure!(!staged, "duplicate --staged");
                staged = true;
            }
            "--only" | "--revision" => {
                let target = match value.as_str() {
                    "--only" => &mut only,
                    _ => &mut revision,
                };
                ensure!(target.is_none(), "duplicate {value}");
                *target = Some(
                    values
                        .next()
                        .ok_or_else(|| anyhow::anyhow!("{value} needs a value"))?
                        .as_str(),
                );
            }
            _ => anyhow::bail!("check [--staged | --revision REV] [--only CHECK_ID]"),
        }
    }
    let source = match (staged, revision) {
        (true, Some(_)) => anyhow::bail!("--staged and --revision cannot be combined"),
        (true, None) => Source::Index,
        (false, Some(revision)) => Source::Revision(revision),
        (false, None) => Source::Worktree,
    };
    Ok(Options { source, only })
}
