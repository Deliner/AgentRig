use super::walk::Walk;
use crate::structural_lint::architecture::rust_semantics::{
    name_asking::{Hearing, Written},
    name_resolution::{ImportLine, LinePlace, is_one_word, lines_of_text},
    syntax_reading::{is_a_module, items_in, lines_in},
};
use hir::{HirFileId, InFile};
use hir_def::{ModuleId, per_ns::Namespace};
use hir_expand::mod_path::{ModPath, PathKind};
use std::collections::{HashMap, HashSet};
use syntax::{AstNode, SyntaxKind, SyntaxNode, ast};

struct TextGroup {
    lines: Vec<ImportLine>,
    items: HashSet<String>,
}

impl TextGroup {
    fn declares(&self, written: &Written<'_>) -> bool {
        let Some(name) = written.path.segments().first() else {
            return false;
        };
        self.items.contains(name.as_str()) && !is_called(written)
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
            let own = line.place().range.contains_range(written.range);
            let asked = own || passed.contains(&line.place());
            !asked && spaces.iter().any(gives)
        })
    }
}

#[derive(Default)]
pub(super) struct TextScopes(HashMap<SyntaxNode, TextGroup>);

impl TextScopes {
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
                    beyond: Beyond::TheCode,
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
        let mut words = tree.descendants_with_tokens();
        let has_own_names =
            words.any(|word| matches!(word.kind(), SyntaxKind::USE_KW | SyntaxKind::MOD_KW));
        let scope = self.asker.semantics().scope(tree);
        let Some(scope) = scope.filter(|_| has_own_names) else {
            return TextScopes::default();
        };
        let module = ModuleId::from(scope.module());
        let groups = tree.descendants();
        let groups = groups.filter(|node| ast::TokenTree::can_cast(node.kind()));
        let groups = groups.map(|group| {
            let lines = InFile::new(file, lines_in(&group));
            let own = TextGroup {
                lines: lines_of_text(self.db, module, lines),
                items: items_in(&group),
            };
            (group, own)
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
            Beyond::TheCode => TextMeaning::of(self.asker.hear(written)),
            Beyond::Nothing => TextMeaning::Missing,
        };
        let opened = match in_code.doubt() {
            Doubt::None => return in_code,
            Doubt::Guessed | Doubt::Unknown => self.by_wildcard(written, at, around),
        };
        let best = match opened.doubt() < in_code.doubt() {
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
        match self.through(written, &within, &wildcards) {
            TextMeaning::Heard(heard) => {
                let names = written.path.segments().len();
                let heard = heard.into_iter();
                let heard = heard.map(|hearing| hearing.behind_a_wildcard(names));
                TextMeaning::Heard(heard.collect())
            }
            other @ (TextMeaning::Missing | TextMeaning::OfTheText) => other,
        }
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
