mod catalog_run;
pub mod commands;
pub mod dispatch;
mod loaded_commands;
#[cfg(test)]
mod tests;

pub use commands::{Command, Configured, Runner};
pub use dispatch::run;
