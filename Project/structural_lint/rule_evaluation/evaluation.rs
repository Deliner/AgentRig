use super::file_measures::{structural_measurements, syntax_analyses};
use super::findings::{finding, mixed_junction, syntax_error};
use super::foreign_code::Declared;
use super::lifting;
use super::program_languages::foreign_programs;
use super::program_roots::program_roots;
use crate::settings_model::paths::globs;
use crate::structural_lint::actionable_findings::Diagnostic;
use crate::structural_lint::architecture;
use crate::structural_lint::languages;
use crate::structural_lint::rule_identities::{ControlFlow, Kind, Reference, Settings, Structure};
use crate::structural_lint::rule_set::{capabilities, lint_config};
use crate::structural_lint::targeting::{file_discovery, inventory::Inventory, lint_targets};
use anyhow::{Context, Result};
use std::collections::{BTreeSet, HashMap, hash_map::Entry};
use std::path::{Path, PathBuf};

struct Evaluation<'a> {
    analyses: HashMap<std::path::PathBuf, languages::Analysis>,
    unparsed: BTreeSet<PathBuf>,
    output: Vec<Diagnostic>,
    // DECISION: D156
    // DECISION: D229
    context: languages::Context<'a>,
    comment_rules: Vec<&'a lint_config::Rule>,
    // DECISION: D225
    // DECISION: D227
    dependency_rules: Vec<DependencyRule<'a>>,
    files: &'a BTreeSet<PathBuf>,
    edges: architecture::Edges,
}
type DependencyCheck =
    fn(&lint_config::Rule, &architecture::Edges, &Inventory) -> Result<Vec<Diagnostic>>;
struct DependencyRule<'a> {
    rule: &'a lint_config::Rule,
    check: DependencyCheck,
}
pub(super) fn evaluate(root: &Path, config: &lint_config::Config) -> Result<Vec<Diagnostic>> {
    let inventory = file_discovery::maintained_inventory(root, &globs(&config.exclude)?)?;
    let pairs = config
        .rules
        .iter()
        .find_map(|rule| rule.pairs.as_deref())
        .unwrap_or_default();
    let unset = Settings::default();
    let mut settings: Vec<&Settings> = config
        .rules
        .iter()
        .filter_map(|rule| rule.architecture.as_ref())
        .collect();
    let undeclared = settings.is_empty();
    if undeclared {
        settings.push(&unset);
    }
    let files: BTreeSet<PathBuf> = inventory.files.iter().cloned().collect();
    let project = Declared::new(root, settings, &files)?;
    let maintained = file_discovery::maintained_files(root, &globs(&[])?)?;
    let maintained: BTreeSet<PathBuf> = maintained.into_iter().collect();
    let mut evaluation = Evaluation {
        analyses: HashMap::new(),
        unparsed: BTreeSet::new(),
        output: Vec::new(),
        context: languages::Context {
            pairs,
            project: &project,
        },
        comment_rules: Vec::new(),
        dependency_rules: Vec::new(),
        files: &maintained,
        edges: architecture::Edges::default(),
    };
    for rule in &config.rules {
        evaluation.measure(root, rule, &inventory)?;
    }
    evaluation.measure_deferred(root, &inventory)?;
    Ok(evaluation.output)
}
impl<'a> Evaluation<'a> {
    fn measure(
        &mut self,
        root: &Path,
        rule: &'a lint_config::Rule,
        inventory: &Inventory,
    ) -> Result<()> {
        match rule.kind {
            Kind::Reference(Reference::Comment) => self.comment_rules.push(rule),
            Kind::Structure(Structure::FileCycle) => self.defer(rule, architecture::file_cycles),
            Kind::Structure(Structure::EntryUse) => self.defer(rule, architecture::entry_uses),
            Kind::Structure(Structure::EntryBypass) => {
                self.defer(rule, architecture::entry_bypasses);
            }
            Kind::Structure(Structure::UnopenedPub) => {
                self.defer(rule, architecture::unopened_pubs);
            }
            Kind::Structure(Structure::DirectoryArchitecture) => {
                self.check_architecture(root, rule, inventory)?;
            }
            Kind::Structure(Structure::ProgramLanguage) => {
                self.output.extend(foreign_programs(root, rule, inventory)?);
            }
            Kind::Structure(Structure::ProgramRoot) => {
                self.output.extend(program_roots(root, rule, inventory)?);
            }
            Kind::ControlFlow(ControlFlow::RepeatedClassification) => {
                let start = self.output.len();
                scalar_findings(root, rule, inventory, self)?;
                repeated(rule, &mut self.output, start);
            }
            Kind::Structure(_)
            | Kind::ControlFlow(_)
            | Kind::Signature(_)
            | Kind::Ownership(_)
            | Kind::Reference(_) => scalar_findings(root, rule, inventory, self)?,
        }
        Ok(())
    }
    fn check_architecture(
        &mut self,
        root: &Path,
        rule: &lint_config::Rule,
        inventory: &Inventory,
    ) -> Result<()> {
        let sources = architecture::Sources {
            root,
            files: self.files,
            inventory,
        };
        let checked = architecture::run(sources, rule)?;
        self.output.extend(checked.findings);
        self.edges.append(checked.edges);
        Ok(())
    }
    fn defer(&mut self, rule: &'a lint_config::Rule, check: DependencyCheck) {
        self.dependency_rules.push(DependencyRule { rule, check });
    }
    // DECISION: D225
    fn measure_deferred(&mut self, root: &Path, inventory: &Inventory) -> Result<()> {
        for DependencyRule { rule, check } in std::mem::take(&mut self.dependency_rules) {
            let found = check(rule, &self.edges, inventory)?;
            self.output.extend(found);
        }
        for rule in std::mem::take(&mut self.comment_rules) {
            scalar_findings(root, rule, inventory, self)?;
            let unused = lifting::unused(rule, inventory, &self.analyses)?;
            self.output.extend(unused);
        }
        Ok(())
    }
}
// DECISION: D206
fn repeated(rule: &lint_config::Rule, output: &mut Vec<Diagnostic>, start: usize) {
    let mut first = HashMap::new();
    for mut item in output.split_off(start) {
        let measured = item.rule == rule.id;
        let Some(classification) = measured.then(|| item.symbol.clone()).flatten() else {
            output.push(item);
            continue;
        };
        match first.entry(classification) {
            Entry::Vacant(place) => {
                let line = item.line.unwrap_or_default();
                place.insert(format!("{}:{line}", item.path));
            }
            Entry::Occupied(place) => {
                let first = place.get();
                item.message = format!("{message}; first at {first}", message = item.message);
                output.push(item);
            }
        }
    }
}
fn scalar_findings(
    root: &Path,
    rule: &lint_config::Rule,
    inventory: &Inventory,
    evaluation: &mut Evaluation<'_>,
) -> Result<()> {
    let targets = lint_targets::select(rule, inventory)?;
    let syntax_rule = capabilities::syntax(rule.kind);
    if syntax_rule {
        return syntax_rule_findings(root, rule, &targets, evaluation);
    }
    for selected in &targets {
        for (line, actual) in structural_measurements(root, rule, selected, inventory)? {
            if let Some(mut item) = finding(rule, selected, actual)? {
                item.line = line;
                evaluation.output.push(item);
            }
        }
    }
    Ok(())
}
fn syntax_rule_findings(
    root: &Path,
    rule: &lint_config::Rule,
    targets: &[lint_targets::Selected<'_>],
    evaluation: &mut Evaluation<'_>,
) -> Result<()> {
    let Evaluation {
        analyses,
        unparsed,
        output,
        context,
        ..
    } = evaluation;
    let unread: Vec<&Path> = targets
        .iter()
        .map(|selected| selected.path)
        .filter(|path| !analyses.contains_key(*path))
        .collect();
    let mut parsed = syntax_analyses(root, &unread, *context)?;
    for selected in targets {
        let path = selected.path;
        let analysis = match analyses.entry(path.to_owned()) {
            Entry::Occupied(place) => place.into_mut(),
            Entry::Vacant(place) => {
                let result = parsed
                    .remove(path)
                    .context("lint analyzes each selected file before measuring it")?;
                place.insert(result?)
            }
        };
        if let Some(line) = analysis.parse_error {
            let unreported = unparsed.insert(path.to_owned());
            output.extend(unreported.then(|| syntax_error(rule, path, line)));
            continue;
        }
        syntax_findings(rule, selected, analysis, output)?;
    }
    Ok(())
}
fn syntax_findings(
    rule: &lint_config::Rule,
    selected: &lint_targets::Selected<'_>,
    analysis: &mut languages::Analysis,
    output: &mut Vec<Diagnostic>,
) -> Result<()> {
    for measured in lifting::unlifted(rule, analysis) {
        if let Some(mut diagnostic) = finding(rule, selected, measured.actual)? {
            diagnostic.line = Some(measured.line);
            diagnostic.symbol = Some(measured.symbol.clone());
            output.push(diagnostic);
        }
    }
    let single = !rule.junctions.mixed();
    if single {
        output.extend(
            analysis
                .mixed_junctions
                .iter()
                .map(|line| mixed_junction(rule, selected.path, *line)),
        );
    }
    Ok(())
}
