use super::project_files::{self, CACHE};
use crate::project_memory::{ARCHIVE, BACKLOG, GLOSSARY, NORTH_STAR, PLAN, SCRATCH};
use crate::project_setup::rust::{ClippySettings, Requirement, build_rustflags, clippy_settings};
use crate::settings_model::paths::IncludeEntries;
use crate::settings_model::project_model::Agent;
use crate::settings_model::project_model::{
    Access, Announcement, Arguments, Check, CheckKind, Command, Config, Flag, Git, Hooks, Key,
    Paths, Program, Route, RouteEvent, Rust, Tools, View, Views,
};
use crate::structural_lint::architecture::{CargoLayout, cargo_layout};
use crate::structural_lint::targeting::inventory::Inventory;
use crate::system_access::fs_with_context as fs;
use anyhow::{Context as _, Result, bail, ensure};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};
type Options<'a> = BTreeMap<&'a str, String>;
pub(super) const SOURCE: &str = "Project";
const MEMORY: &str = "Ledger";
const ORIGIN: &str = "origin";
const KEY: &str = "key";
const MISSING_KEY: &str = "init needs --key KEY: the queue key that names the cards, 2 to 10 uppercase Latin letters such as RIG";
pub fn options<'a>(root: &Path, args: &'a [String]) -> Result<Options<'a>> {
    let mut options: Options<'_> = [
        ("language", "python"),
        ("skills", ".agentrig/skills"),
        ("service", ".agentrig"),
        ("base", "main"),
        ("prefix", "feature/"),
    ]
    .into_iter()
    .map(|(key, value)| (key, value.into()))
    .collect();
    ensure!(
        args.len().is_multiple_of(2),
        "init --key KEY [--language python|rust] [--skills PATH] [--service PATH] [--base BRANCH] [--prefix PREFIX]"
    );
    for pair in args.as_chunks::<2>().0 {
        let name = pair[0].strip_prefix("--").unwrap_or("");
        let known = name == KEY || options.contains_key(name);
        ensure!(known, "unknown init option {}", pair[0]);
        options.insert(name, pair[1].clone());
    }
    let default_skills = !args
        .as_chunks::<2>()
        .0
        .iter()
        .any(|pair| pair[0] == "--skills");
    if default_skills {
        options.insert("skills", format!("{}/skills", options["service"]));
    }
    validate_options(root, &options)?;
    Ok(options)
}
fn validate_options(root: &Path, options: &Options<'_>) -> Result<()> {
    let language = options["language"].as_str();
    ensure!(
        ["python", "rust"].contains(&language),
        "init supports python or rust"
    );
    for key in ["service", "skills"] {
        let path = fs::relative(root, &options[key])?;
        let hidden = [CACHE, SCRATCH].map(|name| path.starts_with(root.join(name)));
        ensure!(
            !hidden.contains(&true),
            "init --{key} {} lies in {CACHE}/ or {SCRATCH}/, which Git does not store",
            options[key]
        );
    }
    // DECISION: D188
    let skills = Path::new(&options["skills"]);
    let overlapping = Agent::ALL.into_iter().find(|agent| {
        let directory = Path::new(agent.skills());
        skills.starts_with(directory) || directory.starts_with(skills)
    });
    if let Some(agent) = overlapping {
        bail!(
            "init --skills {} overlaps {}, which init links to the skills",
            skills.display(),
            agent.skills()
        );
    }
    Ok(())
}
pub struct Scaffold {
    pub config: Config,
    pub rust: CargoLayout,
    pub clippy: Option<ClippySettings>,
    pub existing: Inventory,
}
pub fn scaffold(root: &Path, options: &Options<'_>) -> Result<Scaffold> {
    let python = options["language"] == "python";
    let (rust, clippy, settings) = if python {
        let rust = CargoLayout {
            roots: Vec::new(),
            ..CargoLayout::fallback(SOURCE)
        };
        (rust, None, Rust::default())
    } else {
        // DECISION: D174
        let toolchain = Requirement::inspect(root)?;
        ensure!(
            toolchain.met(),
            "init refused for a Rust project: {toolchain}; no files were written"
        );
        let rust = cargo_layout(root, SOURCE)?;
        let clippy = clippy_settings(root, &rust.manifest)?;
        // DECISION: D239
        let settings = Rust {
            manifest: Some(rust.manifest.clone()),
            rustflags: build_rustflags(root)?,
        };
        (rust, Some(clippy), settings)
    };
    let existing = project_files::existing(root, &options["skills"])?;
    let mut config = config(options, &rust, settings, &existing.files)?;
    config.git.remote = remote(root)?;
    Ok(Scaffold {
        config,
        rust,
        clippy,
        existing,
    })
}
// DECISION: D189
fn remote(root: &Path) -> Result<Option<String>> {
    let Some(repository) = crate::system_access::vcs::Repository::discover(root)? else {
        return Ok(None);
    };
    let remotes = String::from_utf8(repository.run(&["remote"])?)?;
    let origin = remotes.lines().any(|name| name == ORIGIN);
    Ok(origin.then(|| ORIGIN.to_owned()))
}
fn config(
    options: &Options<'_>,
    rust: &CargoLayout,
    settings: Rust,
    existing: &[PathBuf],
) -> Result<Config> {
    let skill_root = &options["skills"];
    let repair = format!("{skill_root}/repair/SKILL.md");
    let discipline = format!("{skill_root}/complexity-discipline");
    let key = options
        .get(KEY)
        .cloned()
        .context(MISSING_KEY)
        .and_then(Key::try_from)?;
    let code = placed(options, rust, existing);
    Ok(Config {
        version: 1,
        capabilities: crate::settings_model::project_model::Capabilities::default(),
        runtime: crate::settings_model::project_model::VERSION.into(),
        key,
        config_skill: repair.clone(),
        paths: paths(options),
        git: git(options),
        commands: commands(options, rust, code)?,
        checks: checks(options, code, existing)?,
        hooks: Hooks {
            routes: routes(options),
            reminder: Some(format!("{discipline}/context-reminder.json")),
            discipline_skill: Some(format!("{discipline}/SKILL.md")),
            protected: vec![format!("{MEMORY}/{NORTH_STAR}.md")],
            project: Vec::new(),
        },
        oracles: BTreeMap::new(),
        tools: tools(&options["service"]),
        rust: settings,
    })
}
fn paths(options: &Options<'_>) -> Paths {
    let service = &options["service"];
    Paths {
        service: service.clone(),
        sources: vec![format!("{SOURCE}/**")],
        memory: MEMORY.into(),
        skills: options["skills"].clone(),
        lint: format!("{service}/lint.yaml"),
        runtime: format!("{CACHE}/runtime"),
    }
}
// DECISION: D150
fn tools(service: &str) -> Tools {
    let installed = vec![format!("{service}/bin/**"), format!("{service}/hooks/*")];
    Tools {
        recognize: Vec::new(),
        locations: installed.clone(),
        entries: installed,
        removed: BTreeMap::new(),
    }
}
fn git(options: &Options<'_>) -> Git {
    Git {
        base: options["base"].clone(),
        prefix: options["prefix"].clone(),
        remote: None,
        pin: None,
        install: None,
        keep: Vec::new(),
    }
}

type Programs = &'static [(
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
)];
// DECISION: D288
const READ: Programs = &[];
const WRITE: Programs = &[(
    "git",
    &[
        "add",
        "commit",
        "rm",
        "mv",
        "restore",
        "switch",
        "checkout",
        "stash",
        "cherry-pick",
        "rebase",
        "branch",
    ],
    // DECISION: D285
    &["--exec", "-x", "--no-verify", "-n"],
)];
fn programs(table: Programs) -> Result<BTreeMap<String, Program>> {
    let strings = |items: &[&str]| items.iter().map(|item| (*item).into()).collect();
    table
        .iter()
        .map(|(name, subcommands, deny)| {
            let deny = deny
                .iter()
                .map(|flag| Flag::try_from(String::from(*flag)))
                .collect::<Result<_>>()?;
            let program = Program {
                subcommands: strings(subcommands),
                deny,
                access: None,
            };
            Ok(((*name).into(), program))
        })
        .collect()
}
fn commands(
    options: &Options<'_>,
    rust: &CargoLayout,
    code: Code,
) -> Result<BTreeMap<String, Command>> {
    let base = |purpose, access, table| -> Result<Command> {
        Ok(Command {
            programs: programs(table)?,
            ..command(purpose, Vec::new(), access)
        })
    };
    let read = base(
        "Run any program to inspect files and Git history; it writes nothing",
        Access::ReadOnly,
        READ,
    )?;
    let mut write = base(
        "Run any program to change project files, and git to change Git state",
        Access::Project,
        WRITE,
    )?;
    // DECISION: D203
    if let Some(git) = write.programs.get_mut("git") {
        git.access = Some(Access::Unconfined);
    }
    Ok([("read", read), ("write", write)]
        .into_iter()
        .chain(language_commands(options, rust, code))
        .map(|(id, command)| (id.into(), command))
        .collect())
}
fn language_commands(
    options: &Options<'_>,
    rust: &CargoLayout,
    code: Code,
) -> Vec<(&'static str, Command)> {
    let rust_project = options["language"] == "rust";
    let purpose = if rust_project {
        "Run the project tests, optionally filtered by test name"
    } else {
        "Run the project tests, optionally filtered by test path"
    };
    // DECISION: D202
    let test = Command {
        accepts_args: Arguments::Operands,
        output: Some(test_views(options)),
        ..command(
            purpose,
            test_command(options, rust, code),
            Access::Unconfined,
        )
    };
    let mut commands = vec![("test", test)];
    if rust_project {
        let check = |purpose, argv| Command {
            accepts_args: Arguments::None,
            ..command(purpose, argv, Access::Unconfined)
        };
        // DECISION: D189
        let format = ["cargo", "fmt", "--manifest-path", &rust.manifest, "--check"];
        commands.push((
            "rustfmt",
            check("Check Rust formatting", format.map(String::from).into()),
        ));
    }
    commands
}
fn command(purpose: &str, argv: Vec<String>, access: Access) -> Command {
    Command {
        purpose: purpose.into(),
        doc: None,
        lifetime: crate::settings_model::project_model::Lifetime::Task,
        argv,
        cwd: ".".into(),
        accepts_args: Arguments::Any,
        access,
        programs: BTreeMap::new(),
        output: None,
        writes: Vec::new(),
        own_sandboxes: false,
        announce: Announcement::Listing,
    }
}
fn test_views(options: &Options<'_>) -> Views {
    let view = |matching: &[&str], tail| View {
        matching: matching.iter().map(|part| (*part).into()).collect(),
        tail,
    };
    let python = options["language"] == "python";
    if python {
        Views {
            success: view(&[], 1),
            failure: view(&["FAILED", "ERROR"], 1),
        }
    } else {
        Views {
            success: view(&["test result:"], 0),
            failure: view(&["FAILED", "panicked", "error", "test result:"], 0),
        }
    }
}
fn test_command(options: &Options<'_>, rust: &CargoLayout, code: Code) -> Vec<String> {
    let python = options["language"] == "python";
    if python {
        let directory = match code {
            Code::InSource => Some(SOURCE),
            Code::AlsoOutside => None,
        };
        let words = ["python3", "-m", "pytest"].into_iter().chain(directory);
        words.map(String::from).collect()
    } else {
        vec![
            "cargo".into(),
            "test".into(),
            "--manifest-path".into(),
            rust.manifest.clone(),
            "--workspace".into(),
        ]
    }
}
fn routes(options: &Options<'_>) -> Vec<Route> {
    let skill_root = &options["skills"];
    let mut routes = vec![Route {
        include: vec![format!("{SOURCE}/**")],
        skill: format!("{skill_root}/refactor-large-directory/SKILL.md"),
        events: vec![RouteEvent::Edit],
        block: true,
    }];
    routes.extend(memory_routes(options));
    routes.push(Route {
        include: memory_files("State"),
        skill: format!("{skill_root}/edit-state/SKILL.md"),
        events: vec![RouteEvent::Check],
        block: true,
    });
    routes.push(Route {
        include: memory_files("Decisions"),
        skill: format!("{skill_root}/norm-or-choice/SKILL.md"),
        events: vec![RouteEvent::Edit],
        block: true,
    });
    routes.push(Route {
        include: vec![format!("{SOURCE}/**")],
        skill: format!("{skill_root}/fail-closed-enforcement/SKILL.md"),
        events: vec![RouteEvent::Edit],
        block: false,
    });
    routes.push(Route {
        include: vec![format!("{MEMORY}/{GLOSSARY}.md")],
        skill: format!("{skill_root}/edit-glossary/SKILL.md"),
        events: vec![RouteEvent::Edit, RouteEvent::Shell],
        block: false,
    });
    routes
}
// DECISION: D282
fn memory_routes(options: &Options<'_>) -> Vec<Route> {
    let skill_root = &options["skills"];
    let cards = [
        (PLAN, "edit-plan"),
        (ARCHIVE, "edit-plan"),
        (BACKLOG, "edit-backlog"),
    ]
    .map(|(directory, skill)| (vec![format!("{MEMORY}/{directory}/**")], skill));
    let registries = [
        ("Decisions", "edit-decisions"),
        ("Invariants", "edit-invariants"),
        ("State", "edit-state"),
    ]
    .map(|(file, skill)| (memory_files(file), skill));
    cards
        .into_iter()
        .chain(registries)
        .map(|(include, skill)| Route {
            include,
            skill: format!("{skill_root}/{skill}/SKILL.md"),
            events: vec![RouteEvent::Edit, RouteEvent::Shell],
            block: false,
        })
        .collect()
}
fn memory_files(file: &str) -> Vec<String> {
    vec![
        format!("{MEMORY}/{file}.md"),
        format!("{MEMORY}/{file}/**/*.md"),
    ]
}
fn checks(options: &Options<'_>, code: Code, existing: &[PathBuf]) -> Result<Vec<Check>> {
    let skill_root = &options["skills"];
    let skill = |name| format!("{skill_root}/{name}/SKILL.md");
    let include = vec![match code {
        Code::InSource => format!("{SOURCE}/**"),
        Code::AlsoOutside => "**".into(),
    }];
    let entries = IncludeEntries {
        include: &include,
        empty: &[],
    };
    let idle = entries.selecting_nothing(existing)?;
    let run = |id, command: &str| Check {
        command: Some(command.into()),
        include: include.clone(),
        empty: idle.iter().copied().cloned().collect(),
        ..check(id, CheckKind::Command, skill("repair"))
    };
    let mut checks = vec![
        check("lint", CheckKind::Lint, skill("repair")),
        check("ledger", CheckKind::Ledger, skill("repair")),
        check("tools", CheckKind::Tools, skill("develop-tools")),
    ];
    let rust_project = options["language"] == "rust";
    // DECISION: D189
    if rust_project {
        checks.push(run("rustfmt", "rustfmt"));
        checks.push(run("rust-test", "test"));
    } else {
        checks.push(run("tests", "test"));
    }
    Ok(checks)
}
#[derive(Clone, Copy)]
enum Code {
    InSource,
    AlsoOutside,
}
fn placed(options: &Options<'_>, rust: &CargoLayout, existing: &[PathBuf]) -> Code {
    let inside = |path: &Path| path.starts_with(SOURCE);
    let python = options["language"] == "python";
    let contained = if python {
        let mut modules = existing
            .iter()
            .filter(|path| path.extension().is_some_and(|extension| extension == "py"));
        modules.all(|path| inside(path))
    } else {
        let mut roots = std::iter::once(&rust.manifest).chain(&rust.roots);
        roots.all(|path| inside(Path::new(path)))
    };
    if contained {
        Code::InSource
    } else {
        Code::AlsoOutside
    }
}
fn check(id: &str, kind: CheckKind, skill: String) -> Check {
    Check {
        id: id.into(),
        kind,
        command: None,
        include: vec!["**".into()],
        empty: Vec::new(),
        skill,
        warning: false,
        affected: Vec::new(),
    }
}
