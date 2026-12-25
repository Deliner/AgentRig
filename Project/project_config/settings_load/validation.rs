use super::check_entries::check_entries;
use crate::settings_model::diagnostics::named_skills::{
    InstalledSkills, validate_named_skill, validate_skill,
};
use crate::settings_model::paths::{IncludeEntries, globs, literal};
use crate::settings_model::project_model::{
    Check, CheckKind, Command, Config, FILE, Git, Hooks, VERSION, module, rig_command,
};
use crate::system_access::fs_with_context as fs;
use crate::system_access::vcs::branch_name;
use anyhow::{Context, Result, ensure};
use std::collections::HashSet;
use std::{collections::BTreeMap, path::Path};

const ANNOUNCED_LIMIT: usize = 16;

fn validate_branches(git: &Git) -> Result<()> {
    ensure!(
        branch_name(&git.base),
        "vcs.base must name a valid git branch without normalization"
    );
    ensure!(
        !git.prefix.is_empty()
            && branch_name(&format!("{}example", git.prefix))
            && !git.base.starts_with(&git.prefix),
        "vcs.prefix must form valid git branches distinct from vcs.base"
    );
    ensure!(
        git.remote.as_deref().is_none_or(branch_name),
        "vcs.remote must name a git remote"
    );
    Ok(())
}

impl Config {
    pub(crate) fn validate(&self, root: &Path) -> Result<()> {
        self.validate_structure(root)?;
        self.capabilities.validate(&self.checks).context(FILE)?;
        if self.capabilities.lint {
            let config = fs::relative(root, &self.paths.lint)?;
            let location = crate::structural_lint::rule_evaluation::Location {
                root,
                config: &config,
            };
            location.load().context("paths.lint")?;
        }
        Ok(())
    }
    pub(crate) fn validate_structure(&self, root: &Path) -> Result<()> {
        self.validate_project(root).context(FILE)?;
        validate_branches(&self.git).with_context(|| module("git"))?;
        self.validate_commands(root)
            .with_context(|| module("commands"))?;
        // DECISION: D218
        let installer = self.git.install.as_ref();
        let known = installer.is_none_or(|name| self.commands.contains_key(name));
        ensure!(
            known,
            "{}: git.install must name a catalog command",
            module("git")
        );
        // DECISION: D287
        globs(&self.git.keep).with_context(|| format!("{}: git.keep", module("git")))?;
        self.validate_checks(root)
            .with_context(|| module("checks"))?;
        self.hooks
            .validate(root, &self.paths.skills)
            .with_context(|| module("hooks"))?;
        self.validate_oracles().with_context(|| module("oracles"))?;
        if let Some(manifest) = &self.rust.manifest {
            fs::relative(root, manifest)
                .with_context(|| format!("{}: manifest", module("rust")))?;
        }
        Ok(())
    }
    fn validate_project(&self, root: &Path) -> Result<()> {
        ensure!(self.version == 1, "version: supported schema is 1");
        ensure!(
            self.runtime == VERSION,
            "runtime: project pins {}, binary is {VERSION}; install the pinned binary",
            self.runtime
        );
        validate_skill(root, &self.config_skill).context("config_skill")?;
        self.validate_paths(root)
    }
    fn validate_paths(&self, root: &Path) -> Result<()> {
        for (label, value) in [
            ("service", &self.paths.service),
            ("memory", &self.paths.memory),
            ("skills", &self.paths.skills),
            ("lint", &self.paths.lint),
            ("runtime", &self.paths.runtime),
        ] {
            fs::relative(root, value).with_context(|| format!("paths.{label}"))?;
        }
        ensure!(
            !self.paths.service.contains(['\n', '\r']) && !self.paths.service.contains("{{"),
            "paths.service cannot contain newlines or Just interpolation syntax"
        );
        ensure!(
            !self.paths.sources.is_empty(),
            "paths.sources cannot be empty"
        );
        globs(&self.paths.sources).context("paths.sources")?;
        Ok(())
    }
    fn validate_commands(&self, root: &Path) -> Result<()> {
        for (id, command) in &self.commands {
            ensure!(name(id), "commands.{id}: invalid command name");
            ensure!(
                !command.argv.is_empty() || command.accepts_args.accepted(),
                "commands.{id}: empty argv requires accepts_args"
            );
            ensure!(
                command.argv.first().is_none_or(|s| !s.is_empty()),
                "commands.{id}: empty executable"
            );
            fs::relative(root, &command.cwd).with_context(|| format!("commands.{id}.cwd"))?;
            validate_writes(root, command).with_context(|| format!("commands.{id}.writes"))?;
        }
        validate_announced(self)
    }
    fn validate_oracles(&self) -> Result<()> {
        for (id, oracle) in &self.oracles {
            ensure!(
                !oracle.target.trim().is_empty() && !oracle.target.starts_with('-'),
                "oracles.{id}: invalid target"
            );
            let check = self
                .checks
                .iter()
                .find(|c| c.id == oracle.check)
                .with_context(|| format!("oracles.{id}: unknown check {}", oracle.check))?;
            ensure!(
                check.kind == CheckKind::Command,
                "oracles.{id}: must reference command check"
            );
        }
        Ok(())
    }
    fn validate_checks(&self, root: &Path) -> Result<()> {
        let mut ids = HashSet::new();
        for check in &self.checks {
            ensure!(
                name(&check.id) && ids.insert(check.id.as_str()),
                "checks: invalid or duplicate ID {}",
                check.id
            );
            globs(&check.include).with_context(|| format!("checks.{}.include", check.id))?;
            ensure!(
                !check.include.is_empty(),
                "checks.{}: empty include",
                check.id
            );
            validate_skill(root, &check.skill)
                .with_context(|| format!("checks.{}.skill", check.id))?;
            check.validate_command(&self.commands)?;
            check.validate_affected(&self.commands)?;
            check_entries(check)
                .try_for_each(IncludeEntries::validate_empty)
                .with_context(|| format!("checks.{}", check.id))?;
        }
        Ok(())
    }
}
impl Check {
    fn validate_affected(&self, commands: &BTreeMap<String, Command>) -> Result<()> {
        let configured = !self.affected.is_empty();
        if configured {
            let command = self
                .command
                .as_ref()
                .context("affected requires a command check")?;
            ensure!(
                commands[command].accepts_args.accepted(),
                "affected command must accept test targets"
            );
        }
        for group in &self.affected {
            ensure!(
                !group.include.is_empty(),
                "affected group requires include paths"
            );
            globs(&group.include).context("affected include paths")?;
            ensure!(
                group
                    .targets
                    .iter()
                    .all(|target| !target.is_empty() && !target.contains('\0')),
                "affected targets must be nonempty and NUL-free"
            );
        }
        Ok(())
    }

    fn validate_command(&self, commands: &BTreeMap<String, Command>) -> Result<()> {
        match (&self.kind, &self.command) {
            (CheckKind::Command, Some(command)) => {
                let spec = commands
                    .get(command)
                    .with_context(|| format!("checks.{}: unknown command {command}", self.id))?;
                ensure!(
                    !spec.argv.is_empty(),
                    "checks.{}: command needs an executable",
                    self.id
                );
            }
            (CheckKind::Command, None) => {
                anyhow::bail!("checks.{}: command is required", self.id)
            }
            (_, Some(_)) => {
                anyhow::bail!("checks.{}: builtin check cannot specify command", self.id)
            }
            _ => {}
        }
        Ok(())
    }
}
impl Hooks {
    // DECISION: D247
    fn validate(&self, root: &Path, directory: &str) -> Result<()> {
        let skills = InstalledSkills { root, directory };
        for route in &self.routes {
            ensure!(!route.include.is_empty(), "hooks.routes: include required");
            ensure!(!route.events.is_empty(), "hooks.routes: events required");
            globs(&route.include).context("hooks.routes.include")?;
            validate_named_skill(skills, &route.skill).context("hooks.routes.skill")?;
        }
        self.validate_order()?;
        self.validate_project_names()?;
        for path in &self.protected {
            let plain = literal(path) == Path::new(path);
            ensure!(
                plain,
                "hooks.protected: {path} is a pattern, and only plain paths are protected; name the directory or each file"
            );
        }
        if let Some(path) = &self.discipline_skill {
            validate_named_skill(skills, path).context("hooks.discipline_skill")?;
        }
        if let Some(path) = &self.reminder {
            ensure!(
                self.discipline_skill.is_some(),
                "hooks.reminder requires hooks.discipline_skill"
            );
            validate_reminder(root, path)?;
        }
        Ok(())
    }
    // DECISION: D280
    fn validate_project_names(&self) -> Result<()> {
        let mut names = HashSet::new();
        for hook in &self.project {
            let name = hook.name();
            ensure!(
                names.insert(name),
                "hooks.project: two project hooks are named {name}"
            );
        }
        Ok(())
    }
    // DECISION: D047
    fn validate_order(&self) -> Result<()> {
        let skills: Vec<&str> = self
            .routes
            .iter()
            .map(|route| route.skill.as_str())
            .collect();
        for (index, skill) in skills.iter().enumerate() {
            let earlier = skills[..index].iter().rposition(|other| other == skill);
            let separated = earlier.filter(|earlier| earlier + 1 != index);
            if let Some(earlier) = separated {
                let between = earlier + 1;
                anyhow::bail!(
                    "hooks.routes[{earlier}] and hooks.routes[{index}] order {skill} both before and after {} (hooks.routes[{between}]); keep the routes of one skill adjacent",
                    skills[between]
                );
            }
        }
        Ok(())
    }
}
fn validate_announced(config: &Config) -> Result<()> {
    let mut names = Vec::new();
    for (id, command) in config.announced_commands() {
        ensure!(
            rig_command(id).is_none(),
            "commands.{id}.announce: the rig puts its own commands into every context"
        );
        ensure!(
            !command.purpose.trim().is_empty(),
            "commands.{id}.announce: a command put into every context needs a purpose"
        );
        names.push(id.as_str());
    }
    ensure!(
        names.len() <= ANNOUNCED_LIMIT,
        "commands: at most {ANNOUNCED_LIMIT} project commands set announce: context; marked: {}",
        names.join(", ")
    );
    Ok(())
}
// DECISION: D254
fn validate_writes(root: &Path, command: &Command) -> Result<()> {
    let unlisted = command.writes.is_empty();
    if unlisted {
        return Ok(());
    }
    let reading = command.access.read_only();
    let mut programs = command.programs.values();
    let overridden = programs.any(|program| program.access.is_some());
    let unenforceable = reading || command.own_sandboxes || overridden;
    ensure!(
        !unenforceable,
        "a command with writes cannot be read-only, set own_sandboxes or give a program its own access"
    );
    for path in &command.writes {
        fs::granted(root, path)?;
    }
    Ok(())
}
fn validate_reminder(root: &Path, path: &str) -> Result<()> {
    let source = fs::read_to_string(fs::relative(root, path)?).context("hooks.reminder")?;
    let value: serde_json::Value = serde_json::from_str(&source).context("hooks.reminder JSON")?;
    let fields = value
        .as_object()
        .context("hooks.reminder must be an object")?;
    for field in fields.keys() {
        ensure!(
            [
                "attention_interval_tokens",
                "full_refresh_interval_tokens",
                "attention_message"
            ]
            .contains(&field.as_str()),
            "hooks.reminder: unknown field {field}"
        );
    }
    if let Some(message) = fields.get("attention_message") {
        ensure!(
            message.as_str().is_some_and(|text| !text.trim().is_empty()),
            "hooks.reminder.attention_message must be a nonempty string"
        );
    }
    let attention = value["attention_interval_tokens"]
        .as_u64()
        .context("hooks.reminder.attention_interval_tokens")?;
    let full = value["full_refresh_interval_tokens"]
        .as_u64()
        .context("hooks.reminder.full_refresh_interval_tokens")?;
    ensure!(
        attention > 0 && full > attention,
        "hooks.reminder: require 0 < attention < full"
    );
    Ok(())
}
fn name(value: &str) -> bool {
    !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}
