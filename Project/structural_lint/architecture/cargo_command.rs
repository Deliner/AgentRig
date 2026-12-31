use crate::system_access::fs_with_context as fs;
use anyhow::{Context, Result};
use globset::{Glob, GlobMatcher};
use std::path::{Path, PathBuf};

const WITHOUT_A_VALUE: [char; 3] = ['q', 'r', 'v'];

pub(super) enum Tested {
    AllBut(Vec<GlobMatcher>),
    Named(Vec<GlobMatcher>),
    Default,
}

impl Tested {
    pub fn of(argv: &[String]) -> Result<Self> {
        let whole = own_words(argv).any(|word| ["--workspace", "--all"].contains(&word));
        if whole {
            return Ok(Self::AllBut(names(&given(argv, &["--exclude"]))?));
        }
        let named = names(&given(argv, &["--package", "-p"]))?;
        Ok(match named.as_slice() {
            [] => Self::Default,
            [_, ..] => Self::Named(named),
        })
    }
}

pub(super) fn manifest(root: &Path, argv: &[String], cwd: &str) -> Result<Option<PathBuf>> {
    let written = given(argv, &["--manifest-path"]);
    let named = match written.first() {
        Some(written) => root.join(cwd).join(written),
        None => manifest_around(root, cwd),
    };
    let Some(manifest) = fs::present(fs::canonicalize(&named))? else {
        return Ok(None);
    };
    let inside = manifest.strip_prefix(root).with_context(|| {
        format!(
            "cargo manifest {} lies outside the project",
            named.display()
        )
    })?;
    Ok(Some(inside.to_path_buf()))
}

fn manifest_around(root: &Path, cwd: &str) -> PathBuf {
    let around = Path::new(cwd).ancestors();
    let mut manifests = around.map(|folder| root.join(folder).join("Cargo.toml"));
    let nearest = manifests.find(|manifest| manifest.is_file());
    nearest.unwrap_or_else(|| root.join("Cargo.toml"))
}

fn own_words(argv: &[String]) -> impl Iterator<Item = &str> {
    argv.iter()
        .map(String::as_str)
        .take_while(|word| *word != "--")
}

fn given<'a>(argv: &'a [String], flags: &[&str]) -> Vec<&'a str> {
    let mut found = Vec::new();
    let mut words = own_words(argv);
    while let Some(word) = words.next() {
        let value = flags.iter().find_map(|flag| behind(word, flag));
        found.extend(match value {
            Some("") => words.next(),
            Some(_) | None => value,
        });
    }
    found
}

fn behind<'a>(word: &'a str, flag: &str) -> Option<&'a str> {
    let is_long = flag.starts_with("--");
    if is_long {
        let value = word.strip_prefix(flag)?;
        return match value {
            "" => Some(value),
            _ => value.strip_prefix('='),
        };
    }
    let letters = word.strip_prefix('-')?;
    let letters = letters.trim_start_matches(WITHOUT_A_VALUE);
    let value = letters.strip_prefix(flag.trim_start_matches('-'))?;
    Some(value.trim_prefix('='))
}

fn names(written: &[&str]) -> Result<Vec<GlobMatcher>> {
    let names = written.iter().map(|written| {
        let (place, fragment) = written.rsplit_once('#').unwrap_or((written, ""));
        let named_by_place = !fragment.starts_with(char::is_alphabetic);
        let versioned = match named_by_place {
            true => place.rsplit('/').next().unwrap_or_default(),
            false => fragment,
        };
        let name = versioned.split(['@', ':']).next().unwrap_or_default();
        Ok(Glob::new(name)?.compile_matcher())
    });
    names.collect()
}
