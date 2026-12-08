// DECISION: D280
use super::group::{self, Stop};
use super::pid_reuse_guard::Identity;
use anyhow::{Context, Result};
use std::{
    io::{Read, Seek, Write},
    os::unix::process::CommandExt,
    path::Path,
    process::{Child, Command, ExitStatus},
    thread,
    time::{Duration, Instant},
};

const POLL: Duration = Duration::from_millis(10);

pub struct Invocation<'a> {
    pub program: &'a Path,
    pub arguments: &'a [String],
    pub directory: &'a Path,
    pub variables: Vec<(&'static str, &'static str)>,
}

pub enum Ended {
    Exited(ExitStatus),
    Overran,
}

pub struct Bounded {
    pub ended: Ended,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

pub fn bounded(invocation: Invocation<'_>, input: &[u8], deadline: Instant) -> Result<Bounded> {
    let mut stdin = tempfile::tempfile()?;
    stdin.write_all(input)?;
    stdin.rewind()?;
    let stdout = tempfile::tempfile()?;
    let stderr = tempfile::tempfile()?;
    let program = invocation.program;
    let mut child = Command::new(program)
        .args(invocation.arguments)
        .current_dir(invocation.directory)
        .envs(invocation.variables)
        .stdin(stdin)
        .stdout(stdout.try_clone()?)
        .stderr(stderr.try_clone()?)
        .process_group(0)
        .spawn()
        .with_context(|| format!("cannot execute {}", program.display()))?;
    let ended = awaited(&mut child, deadline)?;
    Ok(Bounded {
        ended,
        stdout: written(stdout)?,
        stderr: written(stderr)?,
    })
}

fn awaited(child: &mut Child, deadline: Instant) -> Result<Ended> {
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(Ended::Exited(status));
        }
        let overran = Instant::now() >= deadline;
        if overran {
            break;
        }
        thread::sleep(POLL);
    }
    let leader = Identity::read(child.id());
    let unsignaled = leader
        .and_then(|leader| group::signal(&leader, Stop::Forceful))
        .is_err();
    if unsignaled {
        child.kill()?;
    }
    child.wait()?;
    Ok(Ended::Overran)
}

fn written(mut file: impl Read + Seek) -> Result<Vec<u8>> {
    file.rewind()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}
