use super::sample::{Resources, Sample};
use anyhow::Result;
use serde::{Deserialize, Serialize};

#[derive(Clone, Deserialize, Serialize)]
pub struct Identity {
    pub pid: u32,
    pub start_ticks: u64,
    pub boot: String,
}
impl Identity {
    pub fn read(pid: u32) -> Result<Self> {
        Ok(Self {
            pid,
            start_ticks: sample(pid)?.start,
            boot: boot()?,
        })
    }
    pub fn observe(&self) -> Option<Resources> {
        let boot = boot().ok()?;
        let sample = sample(self.pid).ok()?;
        let matches = boot == self.boot && sample.start == self.start_ticks && !sample.zombie;
        matches.then_some(sample.resources)
    }
    pub fn replaced(&self) -> bool {
        let boot = boot().ok();
        let sample = sample(self.pid).ok();
        let rebooted = boot.is_some_and(|boot| boot != self.boot);
        rebooted || sample.is_some_and(|sample| sample.start != self.start_ticks)
    }
}

fn boot() -> Result<String> {
    #[cfg(target_os = "linux")]
    {
        super::linux::boot()
    }
    #[cfg(target_os = "macos")]
    {
        super::macos::boot()
    }
}
fn sample(pid: u32) -> Result<Sample> {
    #[cfg(target_os = "linux")]
    {
        super::linux::sample(pid)
    }
    #[cfg(target_os = "macos")]
    {
        super::macos::sample(pid)
    }
}
