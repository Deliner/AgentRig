// DECISION: D034
use super::pid_reuse_guard::Identity;
use anyhow::{Result, ensure};
use serde_json::{Value, json};

#[derive(Clone, Copy)]
pub(super) enum Stop {
    Graceful,
    Forceful,
}

pub(super) fn populated(leader: &Identity) -> bool {
    let group = -i32::try_from(leader.pid).unwrap_or(i32::MAX);
    // DECISION: D066 unsafe-justification
    let present = unsafe { libc::kill(group, 0) } == 0
        || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM);
    present && !leader.replaced()
}
pub(super) fn observe(leader: &Identity) -> Value {
    json!({"leader": leader.pid, "populated": populated(leader),
        "leader_resources": leader.observe()})
}
pub(super) fn signal(leader: &Identity, stop: Stop) -> Result<()> {
    ensure!(
        populated(leader),
        "process group identity changed; refusing to stop a replacement"
    );
    let signal = match stop {
        Stop::Forceful => libc::SIGKILL,
        Stop::Graceful => libc::SIGTERM,
    };
    // DECISION: D066 unsafe-justification
    let sent = unsafe { libc::killpg(i32::try_from(leader.pid)?, signal) } == 0;
    ensure!(
        sent,
        "process group stop failed: {}",
        std::io::Error::last_os_error()
    );
    Ok(())
}
pub(super) fn current(leader: &Identity) -> bool {
    // DECISION: D066 unsafe-justification
    let group = unsafe { libc::getpgrp() };
    i32::try_from(leader.pid).is_ok_and(|pid| pid == group)
}
