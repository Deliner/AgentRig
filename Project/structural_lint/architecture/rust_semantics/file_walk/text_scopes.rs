use super::walk::Walk;
use crate::structural_lint::architecture::rust_semantics::{
    name_asking::{Hearing, Written},
    name_resolution::{ImportLine, LinePlace, is_one_word, lines_of_text},
    syntax_reading::{TextLine, is_a_module, lines_in, own_names_in},
};
use hir::{HirFileId, InFile};
use hir_def::{ModuleId, per_ns::Namespace};
use hir_expand::mod_path::{ModPath, PathKind};
use std::collections::{HashMap, HashSet};
use syntax::{AstNode, SyntaxNode, TextRange, ast};

struct ReadGroup {
    node: SyntaxNode,
    lines: Vec<TextLine>,
    names: HashSet<String>,
}

impl ReadGroup {
    fn of(node: SyntaxNode) -> Option<Self> {
        let lines = lines_in(&node);
        let names = own_names_in(&node);
        let empty = lines.is_empty() && names.is_empty();
        (!empty).then_some(Self { node, lines, names })
    }
}

struct TextGroup {
    lines: Vec<ImportLine>,
    names: HashSet<String>,
}

impl TextGroup {
    fn declares(&self, written: &Written<'_>) -> bool {
        let Some(name) = written.path.segments().first() else {
            return false;
        };
        self.names.contains(name.as_str()) && !is_called(written)
    }

    fn giving<'t>(
        &'t self,
        written: &'t Written<'_>,
        passed: &'t [LinePlace],
    ) -> impl Iterator<Item = &'t ImportLine> {
        let name = written.path.segments().first();
        let whole = is_one_word(&written.path);
        let spaces = match whole {
            true => written.spaces,
            false => &[Namespace::Types],
        };
        self.lines.iter().filter(move |line| {
            let gives = |space: &Namespace| name.is_some_and(|name| line.may_give(name, *space));
            let own = line.is_written_by(written.range);
            let asked = own || passed.contains(&line.place());
            !asked && spaces.iter().any(gives)
        })
    }
}

#[derive(Default)]
pub(super) struct TextScopes(HashMap<SyntaxNode, TextGroup>);

impl TextScopes {
    pub fn line_of_the_item(&self, word: TextRange, path: &ModPath) -> Option<LinePlace> {
        let lines = self.0.values().flat_map(|group| &group.lines);
        let mut own = lines.filter(|line| line.is_written_by(word) && line.takes_the_item());
        own.find(|line| line.path() == path).map(ImportLine::place)
    }

    pub fn import(&self, word: TextRange) -> bool {
        let mut lines = self.0.values().flat_map(|group| &group.lines);
        lines.any(|line| line.is_written_by(word))
    }

    pub fn learn_rivals(&self, walk: &mut Walk<'_, '_>, text: InFile<&SyntaxNode>) {
        for group in text.value.descendants() {
            let own = self.0.get(&group);
            let lines = own.map_or(&[][..], |own| &own.lines);
            let file = text.file_id;
            walk.asker.learn_rivals_in_a_text(file, &group, lines);
        }
    }

    fn own_names<'t>(
        &'t self,
        around: &'t Groups,
    ) -> impl Iterator<Item = (&'t SyntaxNode, &'t TextGroup)> {
        let groups = around.nodes.iter();
        groups.filter_map(|group| Some((group, self.0.get(group)?)))
    }
}

pub(super) enum TextMeaning {
    Missing,
    OfTheText,
    Heard(Vec<Hearing>),
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Doubt {
    None = 0,
    Guessed = 1,
    Unknown = 2,
}

impl TextMeaning {
    fn of(hearing: Hearing) -> Self {
        match hearing.is_missing() {
            true => Self::Missing,
            false => Self::Heard(vec![hearing]),
        }
    }

    fn doubt(&self) -> Doubt {
        match self {
            Self::Missing => Doubt::Unknown,
            Self::Heard(heard) if !heard.iter().any(Hearing::is_certain) => Doubt::Guessed,
            Self::OfTheText | Self::Heard(_) => Doubt::None,
        }
    }
}

pub(super) struct InText<'t> {
    pub scopes: &'t TextScopes,
    pub group: SyntaxNode,
    pub passed: Vec<LinePlace>,
}

enum Beyond {
    TheCode,
    TheCodeAroundAModule,
    Nothing,
}

struct Groups {
    nodes: Vec<SyntaxNode>,
    beyond: Beyond,
}

enum Start {
    Code(PathKind),
    Text(Groups),
}

impl InText<'_> {
    fn around(&self) -> impl Iterator<Item = SyntaxNode> {
        let around = self.group.ancestors();
        around.take_while(|node| ast::TokenTree::can_cast(node.kind()))
    }

    fn start(&self, path: &ModPath) -> Start {
        match path.kind {
            PathKind::Plain => {
                let mut groups = Vec::from_iter(self.around());
                let module = groups.iter().position(is_a_module);
                groups.truncate(module.map_or(groups.len(), |module| module + 1));
                Start::Text(Groups {
                    nodes: groups,
                    beyond: match module {
                        Some(_) => Beyond::TheCodeAroundAModule,
                        None => Beyond::TheCode,
                    },
                })
            }
            PathKind::Super(up) => {
                let modules = Vec::from_iter(self.around().filter(is_a_module));
                match modules.get(usize::from(up)) {
                    Some(module) => Start::Text(Groups {
                        nodes: vec![module.clone()],
                        beyond: Beyond::Nothing,
                    }),
                    None => {
                        let passed = u8::try_from(modules.len()).unwrap_or(up);
                        Start::Code(PathKind::Super(up.saturating_sub(passed)))
                    }
                }
            }
            PathKind::Crate | PathKind::Abs | PathKind::DollarCrate(_) => Start::Code(path.kind),
        }
    }
}

impl Walk<'_, '_> {
    pub fn text_scopes(&self, file: HirFileId, tree: &SyntaxNode) -> TextScopes {
        let groups = tree.descendants();
        let groups = groups.filter(|node| ast::TokenTree::can_cast(node.kind()));
        let groups = Vec::from_iter(groups.filter_map(ReadGroup::of));
        let has_no_names = groups.is_empty();
        if has_no_names {
            return TextScopes::default();
        }
        let Some(scope) = self.asker.semantics().scope(tree) else {
            return TextScopes::default();
        };
        let module = ModuleId::from(scope.module());
        let groups = groups.into_iter().map(|group| {
            let ReadGroup { node, lines, names } = group;
            let lines = lines_of_text(self.db, module, InFile::new(file, lines));
            (node, TextGroup { lines, names })
        });
        TextScopes(groups.collect())
    }

    pub fn in_text(&mut self, written: &Written<'_>, at: &InText<'_>) -> TextMeaning {
        let has_no_names = at.scopes.0.is_empty();
        if has_no_names {
            return TextMeaning::of(self.asker.hear(written));
        }
        match at.start(&written.path) {
            Start::Code(kind) => {
                let names = written.path.segments().iter().cloned();
                let path = ModPath::from_segments(kind, names);
                TextMeaning::of(self.asker.hear(&Written { path, ..*written }))
            }
            Start::Text(around) => match self.by_name(written, at, &around) {
                TextMeaning::Missing => self.beyond(written, at, &around),
                named @ (TextMeaning::OfTheText | TextMeaning::Heard(_)) => named,
            },
        }
    }

    fn by_name(&mut self, written: &Written<'_>, at: &InText<'_>, around: &Groups) -> TextMeaning {
        for (group, own) in at.scopes.own_names(around) {
            let giving = own.giving(written, &at.passed);
            let named = Vec::from_iter(giving.filter(|line| !line.is_wildcard()));
            let answers_itself = is_one_word(&written.path) && !named.is_empty();
            if answers_itself {
                return TextMeaning::OfTheText;
            }
            let within = InText {
                group: group.clone(),
                passed: at.passed.clone(),
                ..*at
            };
            match self.through(written, &within, &named) {
                TextMeaning::Missing if own.declares(written) => return TextMeaning::OfTheText,
                TextMeaning::Missing => {}
                found @ (TextMeaning::OfTheText | TextMeaning::Heard(_)) => return found,
            }
        }
        TextMeaning::Missing
    }

    fn beyond(&mut self, written: &Written<'_>, at: &InText<'_>, around: &Groups) -> TextMeaning {
        let in_code = match around.beyond {
            Beyond::TheCode | Beyond::TheCodeAroundAModule => {
                TextMeaning::of(self.asker.hear(written))
            }
            Beyond::Nothing => TextMeaning::Missing,
        };
        let opened = match (&around.beyond, in_code.doubt()) {
            (Beyond::TheCode | Beyond::Nothing, Doubt::None) => return in_code,
            _ => self.by_wildcard(written, at, around),
        };
        let nearer = match around.beyond {
            Beyond::TheCodeAroundAModule => opened.doubt() <= in_code.doubt(),
            Beyond::TheCode | Beyond::Nothing => opened.doubt() < in_code.doubt(),
        };
        let best = match nearer {
            true => opened,
            false => in_code,
        };
        match (best, &around.beyond) {
            (TextMeaning::Missing, Beyond::Nothing) => TextMeaning::OfTheText,
            (best, _) => best,
        }
    }

    fn by_wildcard(
        &mut self,
        written: &Written<'_>,
        at: &InText<'_>,
        around: &Groups,
    ) -> TextMeaning {
        let groups = at.scopes.own_names(around);
        let giving = groups.flat_map(|(_, own)| own.giving(written, &at.passed));
        let wildcards = Vec::from_iter(giving.filter(|line| line.is_wildcard()));
        let places = wildcards.iter().map(|line| line.place());
        let within = InText {
            group: at.group.clone(),
            passed: at.passed.iter().copied().chain(places).collect(),
            ..*at
        };
        self.through(written, &within, &wildcards)
    }

    fn through(
        &mut self,
        written: &Written<'_>,
        within: &InText<'_>,
        lines: &[&ImportLine],
    ) -> TextMeaning {
        let Some((name, rest)) = written.path.segments().split_first() else {
            return TextMeaning::Missing;
        };
        let mut heard = Vec::new();
        for line in lines {
            let asked = Written {
                path: line.path_to(name, rest),
                ..*written
            };
            let passed = within.passed.iter().copied().chain([line.place()]);
            let at = InText {
                group: within.group.clone(),
                passed: passed.collect(),
                ..*within
            };
            match self.in_text(&asked, &at) {
                TextMeaning::Missing => {}
                TextMeaning::OfTheText => return TextMeaning::OfTheText,
                TextMeaning::Heard(more) if line.is_wildcard() => {
                    let more = more.into_iter();
                    let names = rest.len() + 1;
                    heard.extend(more.map(|hearing| hearing.behind(self.db, line, names)));
                }
                TextMeaning::Heard(more) => heard.extend(more),
            }
        }
        match heard.is_empty() {
            true => TextMeaning::Missing,
            false => TextMeaning::Heard(heard),
        }
    }
}

fn is_called(written: &Written<'_>) -> bool {
    match written.spaces {
        [Namespace::Macros] => true,
        [Namespace::Types | Namespace::Values] | [] | [_, _, ..] => false,
    }
}
