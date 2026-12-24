// DECISION: D034
mod confinement;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod program_run;

pub use program_run::{
    CATALOG_ROOT, Sandboxing, available, catalog_run, compile_with, confined, tracked,
};
