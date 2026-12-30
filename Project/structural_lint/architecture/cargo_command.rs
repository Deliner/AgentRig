use crate::system_access::fs_with_context as fs;
use anyhow::{Context, Result};
use globset::{Glob, GlobMatcher};
use std::path::{Path, PathBuf};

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
    let written = written.first().copied().unwrap_or("Cargo.toml");
    let named = root.join(cwd).join(written);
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

fn own_words(argv: &[String]) -> impl Iterator<Item = &str> {
    argv.iter()
        .map(String::as_str)
        .take_while(|word| *word != "--")
}

fn given<'a>(argv: &'a [String], flags: &[&str]) -> Vec<&'a str> {
    let mut found = Vec::new();
    let mut words = own_words(argv);
    while let Some(word) = words.next() {
        let is_alone = flags.contains(&word);
        let value = match is_alone {
            true => words.next(),
            false => flags.iter().find_map(|flag| joined(word, flag)),
        };
        found.extend(value);
    }
    found
}

fn joined<'a>(word: &'a str, flag: &str) -> Option<&'a str> {
    let value = word.strip_prefix(flag)?;
    let is_long = flag.starts_with("--");
    match is_long {
        true => value.strip_prefix('='),
        false => Some(value.trim_prefix('=')),
    }
}

fn names(written: &[&str]) -> Result<Vec<GlobMatcher>> {
    let names = written.iter().map(|written| {
        let versioned = written.rsplit('#').next().unwrap_or_default();
        let name = versioned.split(['@', ':']).next().unwrap_or_default();
        Ok(Glob::new(name)?.compile_matcher())
    });
    names.collect()
}
