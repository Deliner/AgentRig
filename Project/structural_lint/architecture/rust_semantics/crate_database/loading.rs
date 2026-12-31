use super::{
    crate_graph::{Dependency, Described, Graph, Joined, Names, SourceText},
    named_files::{AskedFile, NamedFile, NamedFiles},
    outside_crates::outside_crates,
    outside_names::WrittenNames,
};
use crate::structural_lint::architecture::rust_semantics::{
    meaning::{EDITION, Project},
    syntax_reading::{applied_attributes, applies, attributes_of},
};
use anyhow::{Context as _, Result};
use base_db::{CrateBuilderId, CrateOrigin, FileSet, TargetKind, VfsPath};
use cfg::CfgOptions;
use ide_db::RootDatabase;
use span::FileId;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::Path,
};
use syntax::{AstNode, SourceFile, SyntaxNode, ast};

const UNNAMED: &str = "unnamed_root";
const MAKING_MACROS: [&str; 3] = ["proc_macro", "proc_macro_attribute", "proc_macro_derive"];

pub struct CrateCopy<'a> {
    pub home: &'a Path,
    pub root: FileId,
    pub cfg: CfgOptions,
}

pub struct Loaded<'a> {
    pub database: RootDatabase,
    pub copies: Vec<CrateCopy<'a>>,
    pub files: HashMap<FileId, &'a Path>,
}

struct Root<'l, 'a> {
    file: &'a Path,
    name: &'a str,
    reached: BTreeSet<&'a Path>,
    named: Vec<&'l NamedFile<'a>>,
    needs: Vec<Need<'a>>,
    functions: Vec<SyntaxNode>,
}

#[derive(Clone, Copy)]
struct Need<'a> {
    name: &'a str,
    root: &'a Path,
}

impl<'a> Need<'a> {
    fn met_by(&self, id: CrateBuilderId) -> Dependency<'a> {
        let names = Names::Alone;
        let name = self.name;
        Dependency { name, id, names }
    }
}

struct Made {
    id: CrateBuilderId,
    file: FileId,
}

#[derive(Clone, Copy)]
enum Twin {
    StillOpen,
    Ready(CrateBuilderId),
}

type Twins<'a> = BTreeMap<&'a Path, Twin>;
type Crates<'a> = BTreeMap<&'a Path, CrateBuilderId>;

struct Loading<'l, 'a> {
    project: Project<'a>,
    roots: &'l BTreeMap<&'a Path, Root<'l, 'a>>,
    outside: &'l [Dependency<'l>],
    graph: Graph,
    copies: Vec<CrateCopy<'a>>,
    files: HashMap<FileId, &'a Path>,
}

#[derive(Clone, Copy)]
pub struct Known<'l, 'a> {
    pub names: &'l WrittenNames,
    pub files: &'l NamedFiles<'a>,
}

fn address(copy: usize, file: &Path) -> VfsPath {
    VfsPath::new_virtual_path(format!("/copy{copy}/{}", file.display()))
}

fn asked_at(copy: usize, asked: &AskedFile<'_>) -> Option<VfsPath> {
    let mut folder = address(copy, asked.asker);
    folder.pop();
    folder.join(&asked.written)
}

pub fn load<'a>(
    project: Project<'a>,
    known: Known<'_, 'a>,
    builds: &[CfgOptions],
) -> Result<Loaded<'a>> {
    let mut graph = Graph::new()?;
    let outside = outside_crates(&mut graph, known.names)?;
    let roots = project.roots.iter().map(|file| {
        let root = Root::of(project, known, file);
        (root.file, root)
    });
    let mut roots = BTreeMap::from_iter(roots);
    let needs = roots
        .keys()
        .map(|file| (*file, needs_through(&roots, file)));
    for (file, needs) in BTreeMap::from_iter(needs) {
        if let Some(root) = roots.get_mut(file) {
            root.needs = needs;
        }
    }
    let mut loading = Loading {
        project,
        roots: &roots,
        outside: &outside,
        graph,
        copies: Vec::new(),
        files: HashMap::new(),
    };
    for cfg in builds {
        loading.build(cfg)?;
    }
    Ok(Loaded {
        database: loading.graph.database(),
        copies: loading.copies,
        files: loading.files,
    })
}

fn needs_through<'a>(roots: &BTreeMap<&'a Path, Root<'_, 'a>>, file: &Path) -> Vec<Need<'a>> {
    let mut needs = Vec::from_iter(roots[file].needs.iter().copied());
    let mut at = 0;
    while let Some(need) = needs.get(at).copied() {
        at += 1;
        for further in &roots[need.root].needs {
            let known = needs.iter().any(|need| need.name == further.name);
            let fresh = !known && further.root != file;
            needs.extend(fresh.then_some(*further));
        }
    }
    needs
}

impl<'l, 'a> Root<'l, 'a> {
    fn of(project: Project<'a>, known: Known<'l, 'a>, file: &'a Path) -> Self {
        let reached = known.files.reached(project, file);
        let others = project.crates.iter().filter(|(name, root)| {
            let another = *root != file && project.roots.contains(root);
            another && reached.iter().any(|file| known.names.mentions(file, name))
        });
        let needs = Vec::from_iter(others.map(|(name, root)| Need { name, root }));
        let written = SourceFile::parse(&project.texts[file], EDITION).syntax_node();
        let marked =
            |item: &SyntaxNode| ast::Fn::can_cast(item.kind()) && !attributes_of(item).is_empty();
        Self {
            file,
            name: name(project, file),
            reached,
            named: known.files.of(file).collect(),
            needs,
            functions: written.children().filter(marked).collect(),
        }
    }

    fn makes_macros(&self, build: &CfgOptions) -> bool {
        self.functions.iter().any(|function| {
            let attributes = attributes_of(function).into_iter();
            applies(&applied_attributes(build, attributes), &MAKING_MACROS)
        })
    }
}

fn name<'a>(project: Project<'a>, root: &Path) -> &'a str {
    let mut crates = project.crates.iter();
    let named = crates.find(|(_, file)| *file == root);
    named.map_or(UNNAMED, |(name, _)| name)
}

impl<'a> Loading<'_, 'a> {
    fn build(&mut self, cfg: &CfgOptions) -> Result<()> {
        let mut read = Crates::new();
        for root in self.roots.values() {
            let Made { id, file } = self.made(root, cfg)?;
            read.insert(root.file, id);
            self.copies.push(CrateCopy {
                home: root.file,
                root: file,
                cfg: cfg.clone(),
            });
        }
        for root in self.roots.values() {
            let mut twins = Twins::new();
            for need in &root.needs {
                let user = read[root.file];
                match self.graph.depend(user, &need.met_by(read[need.root]))? {
                    Joined::Linked => {}
                    Joined::ACircle => {
                        let twin = self.twin(need.root, cfg, &mut twins)?;
                        self.join_twin(user, need, twin)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn twin(&mut self, file: &'a Path, cfg: &CfgOptions, twins: &mut Twins<'a>) -> Result<Twin> {
        if let Some(twin) = twins.get(file) {
            return Ok(*twin);
        }
        twins.insert(file, Twin::StillOpen);
        let root = &self.roots[file];
        let id = self.made(root, cfg)?.id;
        for need in &root.needs {
            let inner = self.twin(need.root, cfg, twins)?;
            self.join_twin(id, need, inner)?;
        }
        let twin = Twin::Ready(id);
        twins.insert(file, twin);
        Ok(twin)
    }

    fn join_twin(&mut self, user: CrateBuilderId, need: &Need<'_>, twin: Twin) -> Result<()> {
        match twin {
            Twin::StillOpen => {}
            Twin::Ready(id) => {
                self.graph.depend(user, &need.met_by(id))?;
            }
        }
        Ok(())
    }

    fn made(&mut self, root: &Root<'_, 'a>, cfg: &CfgOptions) -> Result<Made> {
        let number = self.files.len();
        let mut folder = FileSet::default();
        let mut file = None;
        for path in &root.reached {
            let named = root.named.iter().filter(|named| named.file == *path);
            let asked = named.filter_map(|named| asked_at(number, &named.asked));
            let source = SourceText {
                paths: asked.chain([address(number, path)]).collect(),
                text: self.project.texts[*path].clone(),
            };
            let id = self.graph.file(&mut folder, source);
            self.files.insert(id, path);
            let is_root = *path == root.file;
            file = is_root.then_some(id).or(file);
        }
        self.graph.own_folder(folder);
        let file = file.with_context(|| format!("no text of {}", root.file.display()))?;
        let id = self.graph.add(Described {
            name: root.name,
            root: file,
            edition: EDITION,
            cfg: cfg.clone(),
            origin: CrateOrigin::Local {
                repo: None,
                name: None,
            },
            target: TargetKind::Lib {
                is_proc_macro: root.makes_macros(cfg),
            },
        });
        for library in self.outside {
            self.graph.depend(id, library)?;
        }
        Ok(Made { id, file })
    }
}
