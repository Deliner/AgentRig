use crate::project_setup::bundle::{self, Files, Links};
use crate::settings_model::project_model::{Context, skill_name};
use crate::system_access::console;
use crate::system_access::fs_with_context as fs;
use anyhow::Result;

pub(super) fn supplied(context: &Context) -> Result<Files> {
    let config = &context.config;
    let mut files = bundle::mod_files(config);
    let skills = context.root.join(&config.paths.skills);
    let entry = fs::present(fs::symlink_metadata(skills))?;
    let linked = entry.is_some_and(|entry| entry.is_symlink());
    if linked {
        console::stdout(format!(
            "left the rig skills as they are: {} is a symbolic link",
            config.paths.skills
        ));
    } else {
        let skills = bundle::skill_files(config);
        // DECISION: D298
        for route in &context.project_skills {
            route.ensure_unclaimed(skills.keys().map(|path| skill_name(path)))?;
        }
        files.extend(skills);
    }
    Ok(files)
}

pub(super) fn missing_links(context: &Context) -> Result<Links> {
    let mut missing = Links::new();
    for (path, target) in bundle::skill_links(&context.config) {
        let link = context.root.join(&path);
        let entry = fs::present(fs::symlink_metadata(link))?;
        let absent = entry.is_none();
        if absent {
            missing.insert(path, target);
        }
    }
    Ok(missing)
}

pub(super) fn restore(context: &Context, links: Links) -> Result<()> {
    for (path, target) in links {
        let link = context.root.join(&path);
        if let Some(parent) = link.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::symlink(target.as_os_str(), &link)?;
        console::stdout(format!("linked {path}"));
    }
    Ok(())
}
