// DECISION: D298
use super::skill_refs::{
    SKILL_FILE, SkillDirectories, frontmatter, project_skill_names, skill_name, skill_names,
    validate_skill,
};
use crate::settings_model::paths::globs;
use crate::settings_model::project_model::{Paths, Route, RouteEvent};
use crate::system_access::fs_with_context as fs;
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::path::{Path, PathBuf};

const FORM: &str = "the directory of the project skills holds only directories with a SKILL.md, neither of them a symbolic link; ask the user to move anything else away";

#[derive(Deserialize)]
struct Applied {
    paths: Vec<String>,
}

pub fn project_skill_files(root: &Path, paths: &Paths) -> Result<Vec<PathBuf>> {
    let directory = paths.project_skills();
    let names = project_skill_names(&root.join(&directory))?;
    let files = names
        .iter()
        .map(|name| Path::new(&directory).join(name).join(SKILL_FILE));
    Ok(files.collect())
}

pub fn project_routes(root: &Path, paths: &Paths) -> Result<Vec<Route>> {
    let files = project_skill_files(root, paths)?;
    let unowned = files.is_empty();
    if unowned {
        return Ok(Vec::new());
    }
    let rig = skill_names(&SkillDirectories::of(root, paths).rig)?;
    let mut routes = Vec::new();
    for file in files {
        let skill = file.to_str().context("skill paths must be UTF-8")?;
        let taken = rig
            .iter()
            .any(|name| name.eq_ignore_ascii_case(skill_name(skill)));
        ensure!(
            !taken,
            "{skill}: a skill of the rig has this name; ask the user to rename the directory of the project skill"
        );
        routes.push(route(root, skill).with_context(|| skill.to_owned())?);
    }
    Ok(routes)
}

fn route(root: &Path, skill: &str) -> Result<Route> {
    let file = root.join(skill);
    let own = fs::canonicalize(&file).context(FORM)? == file;
    ensure!(own, FORM);
    validate_skill(root, skill)?;
    let applied: Applied = serde_json::from_value(frontmatter(&file)?)
        .context("a project skill lists the globs of the files it applies to under `paths`")?;
    let unapplied = applied.paths.is_empty();
    ensure!(!unapplied, "`paths` names no file the skill applies to");
    globs(&applied.paths).context("paths")?;
    Ok(Route {
        include: applied.paths,
        skill: skill.to_owned(),
        events: vec![RouteEvent::Edit],
        block: true,
    })
}
