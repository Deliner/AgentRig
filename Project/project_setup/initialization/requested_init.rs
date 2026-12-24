use super::no_overwrite_init;
use super::wizard;
use anyhow::Result;
use std::path::Path;

pub fn init(root: &Path, args: &[String]) -> Result<i32> {
    let interactive = args == ["--interactive"];
    if interactive {
        return wizard::run(root);
    }
    no_overwrite_init::run(root, args)
}
