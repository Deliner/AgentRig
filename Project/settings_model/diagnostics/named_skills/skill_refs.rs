use crate::settings_model::project_model::{Paths, skill_name};
use crate::settings_model::strict_yaml;
use crate::system_access::fs_with_context as fs;
use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub(super) const SKILL_FILE: &str = "SKILL.md";
// DECISION: D298
pub const PROJECT_RANK: &str = "This skill belongs to the project: it adds to the rig's requirements or tightens them; where it contradicts a skill of the rig, follow the skill of the rig.";

// DECISION: D247
pub(super) fn skill_names(skills: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(skills)? {
        let entry = entry?;
        let described = fs::present(fs::metadata(entry.path().join(SKILL_FILE)))?;
        let listed = described.is_some();
        if listed {
            let name = entry.file_name().into_string();
            names.push(name.map_err(|name| anyhow::anyhow!("skill name {name:?} is not UTF-8"))?);
        }
    }
    names.sort();
    Ok(names)
}

// DECISION: D298
pub(super) fn project_skill_names(directory: &Path) -> Result<Vec<String>> {
    let absent = fs::present(fs::symlink_metadata(directory))?.is_none();
    if absent {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    for name in visible_names(directory)? {
        let path = directory.join(&name);
        let own = fs::symlink_metadata(&path)?.is_dir();
        let leftover = own && !holds_text(&path)?;
        if leftover {
            continue;
        }
        names.push(name);
    }
    names.sort();
    Ok(names)
}
fn holds_text(directory: &Path) -> Result<bool> {
    let described = fs::present(fs::symlink_metadata(directory.join(SKILL_FILE)))?.is_some();
    if described {
        return Ok(true);
    }
    for name in visible_names(directory)? {
        let path = directory.join(name);
        let nested = fs::symlink_metadata(&path)?.is_dir();
        let text = if nested {
            holds_text(&path)?
        } else {
            path.extension().is_some_and(|extension| extension == "md")
        };
        if text {
            return Ok(true);
        }
    }
    Ok(false)
}
fn visible_names(directory: &Path) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for entry in fs::read_dir(directory)? {
        let name = entry?.file_name().into_string();
        let name = name.map_err(|name| anyhow::anyhow!("skill name {name:?} is not UTF-8"))?;
        let visible = !name.starts_with('.');
        if visible {
            names.push(name);
        }
    }
    Ok(names)
}

#[derive(Clone, Copy)]
enum Owner {
    Rig,
    Project,
}

// DECISION: D298
pub struct SkillDirectories {
    pub rig: PathBuf,
    pub project: PathBuf,
}
impl SkillDirectories {
    pub fn of(root: &Path, paths: &Paths) -> Self {
        Self {
            rig: root.join(&paths.skills),
            project: root.join(paths.project_skills()),
        }
    }
    pub fn named(&self, name: &str) -> Result<Option<PathBuf>> {
        let owner = self.owner(name)?;
        owner.map(|owner| self.file(owner, name)).transpose()
    }
    fn owner(&self, name: &str) -> Result<Option<Owner>> {
        let known = |names: Vec<String>| names.iter().any(|known| known == name);
        let supplied = known(skill_names(&self.rig)?);
        if supplied {
            return Ok(Some(Owner::Rig));
        }
        let own = known(project_skill_names(&self.project)?);
        Ok(own.then_some(Owner::Project))
    }
    fn file(&self, owner: Owner, name: &str) -> Result<PathBuf> {
        let directory = match owner {
            Owner::Rig => &self.rig,
            Owner::Project => &self.project,
        };
        Ok(fs::canonicalize(directory.join(name).join(SKILL_FILE))?)
    }
    pub fn text(&self, name: &str) -> Result<String> {
        let Some(owner) = self.owner(name)? else {
            let mut names = skill_names(&self.rig)?;
            names.extend(project_skill_names(&self.project)?);
            bail!(
                "no skill named `{name}` in {rig} or {project}; skills: {names}",
                rig = self.rig.display(),
                project = self.project.display(),
                names = names.join(", ")
            );
        };
        let text = fs::read_to_string(self.file(owner, name)?)?;
        Ok(match owner {
            Owner::Rig => text,
            Owner::Project => format!("{text}\n{PROJECT_RANK}\n"),
        })
    }
}

pub(super) fn frontmatter(path: &Path) -> Result<Value> {
    let source = fs::read_to_string(path)?;
    let opened = source.strip_prefix("---\n");
    let (frontmatter, _) = opened
        .and_then(|rest| rest.split_once("\n---"))
        .context("no frontmatter")?;
    strict_yaml::decode(frontmatter)
}

#[derive(Clone, Copy)]
pub struct InstalledSkills<'a> {
    pub root: &'a Path,
    pub directory: &'a str,
}

pub fn validate_named_skill(skills: InstalledSkills<'_>, value: &str) -> Result<()> {
    let InstalledSkills { root, directory } = skills;
    validate_skill(root, value)?;
    let name = skill_name(value);
    let file = Path::new(directory).join(name).join(SKILL_FILE);
    let named = fs::present(fs::canonicalize(root.join(&file)))?;
    let unreached = named != Some(fs::canonicalize(root.join(value))?);
    if unreached {
        bail!(
            "`just skill {name}` cannot read {value}: it must be the file {file}",
            file = file.display()
        );
    }
    Ok(())
}

pub fn validate_skill(root: &Path, value: &str) -> Result<()> {
    let absolute = Path::new(value).is_absolute();
    if absolute {
        bail!("skill paths must be relative to the repository: {value}");
    }
    let path = fs::canonicalize(root.join(value))?;
    let invalid_location =
        !path.starts_with(root) || path.file_name().is_none_or(|name| name != SKILL_FILE);
    if invalid_location {
        bail!("skill must reference a repository SKILL.md: {value}");
    }
    let source = fs::read_to_string(path)?;
    let invalid_frontmatter = !source.starts_with("---\n")
        || !source.contains("\nname: ")
        || !source.contains("\ndescription: ");
    if invalid_frontmatter {
        bail!("invalid skill frontmatter: {value}");
    }
    Ok(())
}
