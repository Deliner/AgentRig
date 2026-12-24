// DECISION: D179
use crate::settings_model::project_model::Git;
use crate::system_access::console;
use crate::system_access::vcs::Repository;
use anyhow::{Context as _, Result};

enum Replacement {
    FastForward,
    Sent(String),
}

struct Push<'a> {
    remote: &'a str,
    branch: &'a str,
}

impl Push<'_> {
    fn reference(&self) -> String {
        format!("refs/heads/{}", self.branch)
    }

    fn record(&self) -> String {
        format!(
            "refs/agentrig/pushed/{remote}/{branch}",
            remote = self.remote,
            branch = self.branch
        )
    }

    fn arguments(&self, replacement: &Replacement) -> Vec<String> {
        let reference = self.reference();
        let lease = match replacement {
            Replacement::FastForward => None,
            Replacement::Sent(sent) => Some(format!("--force-with-lease={reference}:{sent}")),
        };
        let target = [self.remote.to_owned(), format!("{reference}:{reference}")];
        ["push".to_owned()]
            .into_iter()
            .chain(lease)
            .chain(target)
            .collect()
    }

    fn send(&self, repository: &Repository<'_>, replacement: &Replacement) -> Result<()> {
        let arguments = self.arguments(replacement);
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        repository.run(&arguments).map(drop).map_err(|error| {
            anyhow::anyhow!(
                "{branch} not pushed to {remote}: {error:#}\nretry: git {retry}",
                branch = self.branch,
                remote = self.remote,
                retry = shell_words::join(&arguments)
            )
        })
    }

    fn send_feature(&self, repository: &Repository<'_>) -> Result<()> {
        let tip = repository.resolve(&self.reference())?;
        let sent = self.sent(repository)?;
        self.send(repository, &Replacement::FastForward)
            .or_else(|refused| match sent {
                Some(sent) => self.send(repository, &Replacement::Sent(sent)),
                None => Err(refused),
            })?;
        repository
            .run(&["update-ref", &self.record(), &tip])
            .with_context(|| {
                format!(
                    "{branch} pushed to {remote}, but the pushed revision was not recorded",
                    branch = self.branch,
                    remote = self.remote
                )
            })?;
        Ok(())
    }

    fn sent(&self, repository: &Repository<'_>) -> Result<Option<String>> {
        let record = self.record();
        let found = repository.run(&["for-each-ref", "--format=%(objectname)", &record])?;
        let revision = String::from_utf8(found)?.trim().to_owned();
        let recorded = !revision.is_empty();
        Ok(recorded.then_some(revision))
    }
}

pub(super) fn merged(repository: &Repository<'_>, settings: &Git, feature: &str) -> i32 {
    let Some(remote) = settings.remote.as_deref() else {
        return 0;
    };
    let base = Push {
        remote,
        branch: &settings.base,
    };
    let feature = Push {
        remote,
        branch: feature,
    };
    let outcomes = [
        (
            base.branch,
            base.send(repository, &Replacement::FastForward),
        ),
        (feature.branch, feature.send_feature(repository)),
    ];
    let mut pushed = Vec::new();
    let mut failed = false;
    for (branch, outcome) in outcomes {
        match outcome {
            Ok(()) => pushed.push(branch),
            Err(failure) => {
                failed = true;
                console::stderr(format!("merge kept; {failure:#}"));
            }
        }
    }
    let reported = !pushed.is_empty();
    if reported {
        console::stdout(format!("pushed {} to {remote}", pushed.join(", ")));
    }
    i32::from(failed)
}

pub(super) fn committed(repository: &Repository<'_>, settings: &Git) -> Result<i32> {
    let Some(remote) = settings.remote.as_deref() else {
        return Ok(0);
    };
    let (branch, _) = repository.commit_context()?;
    let unprefixed = !branch.starts_with(&settings.prefix);
    if unprefixed {
        return Ok(0);
    }
    let push = Push {
        remote,
        branch: &branch,
    };
    let Err(failure) = push.send_feature(repository) else {
        console::stdout(format!("pushed {branch} to {remote}"));
        return Ok(0);
    };
    console::stderr(format!(
        "WARNING: commit kept; {failure:#}\nthe next commit or feature-merge pushes it again"
    ));
    Ok(1)
}
