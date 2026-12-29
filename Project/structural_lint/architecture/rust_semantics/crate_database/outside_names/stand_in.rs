use super::{name_tree::NameTree, spelling::Spelling};
use crate::structural_lint::architecture::rust_semantics::meaning::EDITION;
use hir_def::per_ns::Namespace;
use std::collections::BTreeSet;
use syntax::{
    AstNode, SourceFile,
    ast::{self, HasModuleItem, HasName, HasVisibility},
};

const STANDARD: &str = include_str!("standard_library.txt");
const NAMED_ONLY: &str = "($($told:tt)*) {}";

#[derive(Clone, Copy)]
enum Library {
    Standard,
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Made {
    Module = 0,
    Constant = 1,
    Function = 2,
    Macro = 3,
}

impl Made {
    fn space(self) -> Namespace {
        match self {
            Self::Module => Namespace::Types,
            Self::Constant | Self::Function => Namespace::Values,
            Self::Macro => Namespace::Macros,
        }
    }

    fn is_macro(self) -> bool {
        match self {
            Self::Module | Self::Constant | Self::Function => false,
            Self::Macro => true,
        }
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Declared {
    made: Made,
    name: String,
}

pub(super) fn standard(names: &NameTree) -> String {
    let known = SourceFile::parse(STANDARD, EDITION).tree();
    let declared = known.items().filter_map(|item| declares(&item));
    let macros = declared.filter(|declared| declared.made.is_macro());
    let macros = Vec::from_iter(macros.map(|declared| declared.name));
    let maker = Maker {
        library: Library::Standard,
        inside: Spelling::Lower,
        elsewhere: &macros.iter().map(String::as_str).collect(),
    };
    let text = maker.completed(names, known.items().collect());
    format!("#![feature(lang_items)]\n#![no_core]\n{text}")
}

pub(super) fn other(names: &NameTree, crates: &BTreeSet<&str>) -> String {
    let maker = Maker {
        library: Library::Other,
        inside: Spelling::Lower,
        elsewhere: crates,
    };
    format!("#![no_core]\n{}", maker.text(names, &BTreeSet::new()))
}

pub fn only_named(definition: &ast::MacroDef) -> bool {
    let text = definition.syntax().text().to_string();
    text.ends_with(NAMED_ONLY)
}

fn is_known(declared: &BTreeSet<Declared>, name: &str) -> bool {
    let holds = |made| {
        let name = name.to_owned();
        declared.contains(&Declared { made, name })
    };
    let only_a_macro = match Spelling::of(name) {
        Spelling::Lower => holds(Made::Macro),
        Spelling::Camel | Spelling::Upper => false,
    };
    only_a_macro || holds(Made::Module)
}

fn declares(item: &ast::Item) -> Option<Declared> {
    let (made, name) = match item {
        ast::Item::MacroRules(item) => (Made::Macro, item.name()),
        ast::Item::MacroDef(item) => (Made::Macro, item.name()),
        ast::Item::Fn(item) => (Made::Function, item.name()),
        ast::Item::Module(item) => (Made::Module, item.name()),
        ast::Item::Enum(item) => (Made::Module, item.name()),
        ast::Item::Struct(item) => (Made::Module, item.name()),
        ast::Item::Trait(item) => (Made::Module, item.name()),
        ast::Item::AsmExpr(_)
        | ast::Item::Const(_)
        | ast::Item::ExternBlock(_)
        | ast::Item::ExternCrate(_)
        | ast::Item::Impl(_)
        | ast::Item::MacroCall(_)
        | ast::Item::Static(_)
        | ast::Item::TypeAlias(_)
        | ast::Item::Union(_)
        | ast::Item::Use(_) => return None,
    };
    let name = name?.text().to_string();
    Some(Declared { made, name })
}

fn given(item: &ast::Item) -> Vec<String> {
    let ast::Item::Use(line) = item else {
        return Vec::new();
    };
    let trees = line.syntax().descendants();
    let trees = trees.filter_map(ast::UseTree::cast);
    let names = trees.flat_map(|tree| {
        let name = tree.path().and_then(|path| path.segment()?.name_ref());
        let name = name.map(|name| name.text().to_string());
        let opened = tree.star_token().and(name.as_deref());
        let opened = opened.map(|opened| given_in(line, opened));
        name.clone()
            .into_iter()
            .chain(opened.into_iter().flatten())
            .collect::<Vec<_>>()
    });
    names.collect()
}

fn given_in(line: &ast::Use, module: &str) -> Vec<String> {
    let whole = line.syntax().ancestors().last();
    let modules = whole.into_iter().flat_map(|whole| whole.descendants());
    let mut modules = modules.filter_map(ast::Module::cast);
    let named = |inner: &ast::Module| inner.name().is_some_and(|name| name.text() == module);
    let items = modules.find(named).and_then(|module| module.item_list());
    let items = items.into_iter().flat_map(|list| list.items());
    items.flat_map(|item| given(&item)).collect()
}

struct Maker<'c> {
    library: Library,
    inside: Spelling,
    elsewhere: &'c BTreeSet<&'c str>,
}

impl Maker<'_> {
    fn completed(&self, names: &NameTree, known: Vec<ast::Item>) -> String {
        let mut declared = BTreeSet::new();
        let mut text = String::new();
        for item in known {
            if let ast::Item::Module(module) = &item {
                text.push_str(&self.module_text(names, module));
            } else {
                text.push_str(&item.syntax().text().to_string());
            }
            text.push('\n');
            declared.extend(declares(&item));
        }
        text + &self.text(names, &declared)
    }

    fn module_text(&self, names: &NameTree, module: &ast::Module) -> String {
        let name = module.name().map(|name| name.text().to_string());
        let name = name.unwrap_or_default();
        let items = module.item_list().into_iter();
        let items = items.flat_map(|list| list.items());
        let items = Vec::from_iter(items);
        let inner = names.get(&name).cloned().unwrap_or_default();
        let inner = inner.without(&items.iter().flat_map(given).collect());
        let inner = self.completed(&inner, items);
        let opened = module.visibility().map_or("", |_| "pub ");
        format!("{opened}mod {name} {{ {inner} }}")
    }

    fn text(&self, names: &NameTree, declared: &BTreeSet<Declared>) -> String {
        let made = names.names().flat_map(|(name, inner)| {
            let kinds = match is_known(declared, name) {
                true => &[],
                false => self.kinds(name, inner),
            };
            let kinds = kinds.iter();
            let fresh = kinds.filter(move |made| {
                let made = **made;
                let name = name.clone();
                inner.may_be_in(made.space()) && !declared.contains(&Declared { made, name })
            });
            fresh.map(move |made| self.item(*made, name, inner))
        });
        made.collect()
    }

    fn kinds(&self, name: &str, inner: &NameTree) -> &'static [Made] {
        let known_elsewhere = self.elsewhere.contains(name) && !inner.is_a_place();
        match (self.library, Spelling::of(name)) {
            (Library::Other, Spelling::Camel) => &[Made::Module, Made::Constant, Made::Macro],
            (Library::Other, Spelling::Upper) => &[Made::Module, Made::Constant],
            (Library::Standard, Spelling::Upper) => &[Made::Constant],
            (Library::Standard, Spelling::Camel) if self.inside.is_camel() => {
                &[Made::Module, Made::Constant]
            }
            (Library::Standard, Spelling::Camel) => &[Made::Module],
            (Library::Standard, Spelling::Lower) if inner.is_a_place() => &[Made::Module],
            (Library::Other, Spelling::Lower) if inner.is_opened() => &[Made::Module],
            (Library::Standard, Spelling::Lower) if known_elsewhere => {
                &[Made::Module, Made::Function]
            }
            (Library::Other, Spelling::Lower) if known_elsewhere => &[Made::Function, Made::Macro],
            (Library::Standard | Library::Other, Spelling::Lower) => {
                &[Made::Module, Made::Function, Made::Macro]
            }
        }
    }

    fn item(&self, made: Made, name: &str, inner: &NameTree) -> String {
        match made {
            Made::Module => {
                let maker = Self {
                    inside: Spelling::of(name),
                    ..*self
                };
                let inner = maker.text(inner, &BTreeSet::new());
                format!("pub mod {name} {{ {inner} }}\n")
            }
            Made::Constant => format!("pub const {name}: () = ();\n"),
            Made::Function => format!("pub fn {name}() {{}}\n"),
            Made::Macro => format!("pub macro {name}{NAMED_ONLY}\n"),
        }
    }
}
