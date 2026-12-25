use super::job::owner;
use super::pid_reuse_guard::Identity;
use super::{group, stored_jobs};
use crate::settings_model::project_model::Context;
use crate::system_access::fs_with_context::{self as fs, OpenOptions};
use anyhow::{Result, ensure};
use std::{
    path::Path,
    time::{Duration, Instant},
};

pub(super) fn run(context: &Context, id: &str) -> Result<()> {
    let runtime = &context.runtime;
    let record = stored_jobs::load(runtime, id)?;
    ensure!(
        record.project == context.root,
        "run belongs to the project in {}; stop it there",
        record.project.display()
    );
    ensure!(
        owner().as_ref() == Some(&record.owner),
        "run belongs to another owner; set WORKER_OWNER to its recorded owner explicitly"
    );
    ensure!(
        record.background,
        "run has no process group containment; refusing to claim descendant cleanup"
    );
    let Some(leader) = &record.group else {
        request(runtime, id)?;
        let adopted = stored_jobs::load(runtime, id)?.group.is_some();
        if adopted {
            return run(context, id);
        }
        return Ok(());
    };
    let already_stopped = !group::populated(leader);
    if already_stopped {
        return Ok(());
    }
    request(runtime, id)?;
    terminate(leader)
}
fn terminate(leader: &Identity) -> Result<()> {
    group::signal(leader, group::Stop::Graceful)?;
    let stopped = wait(leader);
    if stopped {
        return Ok(());
    }
    group::signal(leader, group::Stop::Forceful)?;
    ensure!(
        wait(leader),
        "process group still has live processes after forced termination"
    );
    Ok(())
}
fn request(runtime: &Path, id: &str) -> Result<()> {
    fs::open_with(
        OpenOptions::new().create(true).truncate(false).write(true),
        stored_jobs::directory(runtime)
            .join(id)
            .join("stop-requested"),
    )?
    .sync_all()?;
    Ok(())
}
fn wait(leader: &Identity) -> bool {
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        let empty = !group::populated(leader);
        if empty {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}
