use super::cargo_targets::{Built, Kind};
use crate::system_access::fs_with_context as fs;
use anyhow::{Context, Result};
use globset::{Glob, GlobMatcher};
use std::path::{Path, PathBuf};

const WITHOUT_A_VALUE: [char; 3] = ['q', 'r', 'v'];
const NAMED: [(&str, Kind); 4] = [
    ("--bin", Kind::Program),
    ("--example", Kind::Example),
    ("--test", Kind::Test),
    ("--bench", Kind::Bench),
];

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
            [] if calls_cargo(argv) => Self::Default,
            [] => Self::AllBut(Vec::new()),
            [_, ..] => Self::Named(named),
        })
    }
}

enum Wanted {
    Each(Kind),
    Tested,
    Benched,
    Named { kind: Kind, names: Vec<GlobMatcher> },
}

impl Wanted {
    fn by_flag(flag: &str) -> Vec<Self> {
        match flag {
            "--lib" => vec![Self::Each(Kind::Library)],
            "--bins" => vec![Self::Each(Kind::Program)],
            "--examples" => vec![Self::Each(Kind::Example)],
            "--tests" => vec![Self::Tested],
            "--benches" => vec![Self::Benched],
            "--all-targets" => vec![
                Self::Each(Kind::Library),
                Self::Each(Kind::Program),
                Self::Each(Kind::Example),
                Self::Tested,
                Self::Benched,
            ],
            _ => Vec::new(),
        }
    }

    fn takes(&self, built: &Built) -> bool {
        match self {
            Self::Each(kind) => *kind == built.kind,
            Self::Tested => built.is_tested(),
            Self::Benched => built.is_benched(),
            Self::Named { kind, names } => {
                *kind == built.kind && names.iter().any(|name| name.is_match(&built.name))
            }
        }
    }
}

pub(super) struct Targets(Vec<Wanted>);

impl Targets {
    pub fn of(argv: &[String]) -> Result<Self> {
        let mut wanted = Vec::from_iter(own_words(argv).flat_map(Wanted::by_flag));
        for (flag, kind) in NAMED {
            let names = given(argv, &[flag]);
            let is_given = !names.is_empty();
            if is_given {
                let names = names
                    .into_iter()
                    .map(|name| Ok(Glob::new(name)?.compile_matcher()));
                let names = names.collect::<Result<_>>()?;
                wanted.push(Wanted::Named { kind, names });
            }
        }
        let only_texts = own_words(argv).any(|word| word == "--doc");
        let by_default = wanted.is_empty() && !only_texts;
        if by_default {
            wanted.extend(match calls_cargo(argv) {
                true => vec![Wanted::Tested],
                false => Wanted::by_flag("--all-targets"),
            });
        }
        Ok(Self(wanted))
    }

    pub fn run(&self, built: &Built) -> bool {
        built.lists_its_tests() && self.0.iter().any(|wanted| wanted.takes(built))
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

fn calls_cargo(argv: &[String]) -> bool {
    let mut programs = argv.iter().filter_map(|word| Path::new(word).file_name());
    programs.any(|program| program == "cargo")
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
