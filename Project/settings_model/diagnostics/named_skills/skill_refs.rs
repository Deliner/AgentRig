use crate::system_access::fs_with_context as fs;
use anyhow::{Result, bail};
use std::{
    ffi::OsStr,
    path::{Path, PathBuf},
};

const SKILL_FILE: &str = "SKILL.md";

pub fn skill_name(path: &str) -> &str {
    let directory = Path::new(path).parent().and_then(Path::file_name);
    directory.and_then(OsStr::to_str).unwrap_or(path)
}

// DECISION: D247
fn skill_names(skills: &Path) -> Result<Vec<String>> {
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

pub fn skill_file(skills: &Path, name: &str) -> Result<PathBuf> {
    let names = skill_names(skills)?;
    let unknown = !names.iter().any(|known| known == name);
    if unknown {
        bail!(
            "no skill named `{name}` in {skills}; skills: {names}",
            skills = skills.display(),
            names = names.join(", ")
        );
    }
    Ok(fs::canonicalize(skills.join(name).join(SKILL_FILE))?)
}

pub fn skill_text(skills: &Path, name: &str) -> Result<String> {
    Ok(fs::read_to_string(skill_file(skills, name)?)?)
}

pub fn named_skill(skills: &Path, name: &str) -> Result<Option<PathBuf>> {
    let known = skill_names(skills)?.iter().any(|known| known == name);
    known.then(|| skill_file(skills, name)).transpose()
}

#[derive(Clone, Copy)]
pub struct ProjectSkills<'a> {
    pub root: &'a Path,
    pub directory: &'a str,
}

pub fn validate_named_skill(skills: ProjectSkills<'_>, value: &str) -> Result<()> {
    let ProjectSkills { root, directory } = skills;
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
