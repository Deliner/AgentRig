use super::pieces::Pieces;
use super::roles::{Passed, Role};
use super::stand::{Stand, Way, braced};
use crate::structural_lint::architecture::extraction::references::{
    GivenWord, MacroCall, MadeName, Source,
};
use crate::structural_lint::architecture::extraction::rust::standard_library::{
    gives_its_names, standard_path, without_code,
};
use crate::structural_lint::architecture::extraction::rust::syntax::compact;
use grammar_names::{Syntax, field, node};
use std::collections::{HashSet, VecDeque};
use tree_sitter::Node;

pub struct TextWord<'t> {
    pub node: Node<'t>,
    pub way: Way,
    pub held: Held,
}

#[derive(Clone, Copy)]
pub struct Held {
    pub call: usize,
    pub block: usize,
    pub likely: bool,
}

#[derive(Clone, Copy)]
pub(super) enum Among {
    Items,
    Code,
    Hidden,
}

impl Among {
    pub fn hidden(self) -> bool {
        match self {
            Self::Hidden => true,
            Self::Items | Self::Code => false,
        }
    }
}

pub(super) struct TextCall {
    pub call: MacroCall,
    pub among: Among,
    pub holder: Option<usize>,
}

// DECISION: D105
#[derive(Default)]
pub(super) struct TextBlock {
    pub around: Option<usize>,
    pub calls: Vec<usize>,
}

// DECISION: D105
pub(super) struct Text<'t> {
    pub calls: Vec<TextCall>,
    pub blocks: Vec<TextBlock>,
    pub words: Vec<TextWord<'t>>,
}

struct Group<'t> {
    node: Node<'t>,
    call: usize,
    names: usize,
    block: usize,
    depth: usize,
    role: Role,
}

struct OpenedBlock {
    index: usize,
    names: usize,
}

struct Reader<'a, 't> {
    source: &'a Source<'a>,
    wanted: &'a dyn Fn(&str) -> bool,
    text: Text<'t>,
    given: HashSet<String>,
    groups: VecDeque<Group<'t>>,
}

impl<'t> Text<'t> {
    pub fn of_a_call(
        source: &Source<'_>,
        call: Node<'t>,
        wanted: &dyn Fn(&str) -> bool,
    ) -> Option<Self> {
        let name = compact(source.text(call.field(field!(rust "macro"))?));
        let silent = without_code(&name);
        if silent {
            return None;
        }
        let holder = statement(call).parent().map(|holder| holder.node_name());
        let among = match holder {
            Some(node!(rust "source_file") | node!(rust "declaration_list")) => Among::Items,
            _ => Among::Code,
        };
        let whole = TextCall::new(name, call.start_byte(), among);
        Some(Self::read(source, wanted, whole, text(call)?))
    }

    pub fn of_a_rule(source: &Source<'_>, body: Node<'t>, wanted: &dyn Fn(&str) -> bool) -> Self {
        let whole = TextCall::new(String::new(), body.start_byte(), Among::Items);
        Self::read(source, wanted, whole, body)
    }

    fn read(
        source: &Source<'_>,
        wanted: &dyn Fn(&str) -> bool,
        whole: TextCall,
        text: Node<'t>,
    ) -> Self {
        let mut reader = Reader {
            source,
            wanted,
            text: Self {
                calls: vec![whole],
                blocks: vec![TextBlock::default()],
                words: Vec::new(),
            },
            given: HashSet::new(),
            groups: VecDeque::from([Group {
                node: text,
                call: 0,
                names: 0,
                block: 0,
                depth: 0,
                role: Role::Items,
            }]),
        };
        while let Some(group) = reader.groups.pop_front() {
            reader.pass(&group);
        }
        reader.finished()
    }
}

impl TextCall {
    fn new(path: String, at: usize, among: Among) -> Self {
        let call = MacroCall {
            path,
            at,
            names: Vec::new(),
            words: Vec::new(),
        };
        Self {
            call,
            among,
            holder: None,
        }
    }

    fn note(&mut self, made: Option<MadeName>) {
        let within_a_block = self.call.path.is_empty() && self.among.hidden();
        self.call.names.extend(made.map(|name| MadeName {
            made: match within_a_block {
                true => name.made.within_a_block(),
                false => name.made,
            },
            ..name
        }));
    }

    fn settle(&mut self) {
        let MacroCall { path, words, .. } = &mut self.call;
        let standard = standard_path(path);
        if standard {
            words.clear();
            self.among = match gives_its_names(path) {
                true => self.among,
                false => Among::Hidden,
            };
        }
        let mut seen = HashSet::new();
        words.retain(|word| seen.insert(word.clone()));
    }
}

impl<'t> Reader<'_, 't> {
    fn pass(&mut self, group: &Group<'t>) {
        let pieces = &Pieces::of(group.node, group.depth);
        let mut passed = Passed::default();
        for index in 0..pieces.len() {
            let source = self.source;
            let stand = Stand {
                source,
                pieces,
                index,
            };
            passed.meet(&stand);
            if let Some(word) = stand.word() {
                let made = passed.made(&group.role, &stand);
                let variant = made.as_ref().is_some_and(|name| name.made.varies());
                self.text.calls[group.names].note(made);
                let held = self.handed(group, &stand);
                let named = word.node_name() == node!(rust "identifier");
                let read = named && !variant;
                let way = read.then(|| stand.way());
                self.text.words.extend(way.flatten().map(|way| TextWord {
                    node: word,
                    way,
                    held,
                }));
            }
            if let Some(token) = stand.token() {
                let opened = token.node_name() == node!(rust "token_tree");
                let role = opened.then(|| passed.within(&group.role, &stand));
                let inner = role.and_then(|role| self.entered(group, &stand, role));
                self.groups.extend(inner);
                passed.leave(token);
            }
        }
    }

    fn handed(&mut self, group: &Group<'t>, stand: &Stand<'_, 't>) -> Held {
        let given = self.given_word(group, stand);
        let likely = given.as_ref().is_some_and(|given| given.likely);
        self.text.calls[group.call].call.words.extend(given);
        Held {
            call: group.call,
            block: group.block,
            likely,
        }
    }

    fn given_word(&self, group: &Group<'_>, stand: &Stand<'_, '_>) -> Option<GivenWord> {
        let name = stand.text(stand.token());
        let TextCall { call, among, .. } = &self.text.calls[group.call];
        let sought = name.starts_with('$') || (self.wanted)(&name);
        let given = sought && !call.path.is_empty();
        let entry = match among {
            Among::Items => group.role.lists_only_items(),
            Among::Code | Among::Hidden => false,
        };
        let argument = group.role.takes_arguments() && stand.as_an_argument();
        given.then(|| {
            let listed = entry && stand.as_an_entry();
            GivenWord {
                name,
                position: stand.position(),
                likely: argument || listed,
            }
        })
    }

    fn entered(
        &mut self,
        holder: &Group<'t>,
        stand: &Stand<'_, 't>,
        role: Role,
    ) -> Option<Group<'t>> {
        let node = stand.token()?;
        let path = stand.as_the_text_of();
        let silent = path.as_deref().is_some_and(without_code);
        let skipped = silent || stand.as_an_attribute();
        if skipped {
            return None;
        }
        let Some(path) = path else {
            return Some(self.grouped(node, holder, role));
        };
        let outermost = holder.block == 0;
        let among = match (role, self.text.calls[holder.call].among) {
            (Role::Items, Among::Items) if outermost => Among::Items,
            (Role::Items | Role::Code, Among::Items | Among::Code) if outermost => Among::Code,
            _ => Among::Hidden,
        };
        let call = TextCall {
            holder: Some(holder.call),
            ..TextCall::new(path, node.start_byte(), among)
        };
        let index = self.add(call, holder.block);
        Some(Group {
            node,
            call: index,
            names: index,
            block: holder.block,
            depth: 0,
            role: Role::Items,
        })
    }

    fn grouped(&mut self, node: Node<'t>, holder: &Group<'t>, role: Role) -> Group<'t> {
        let opened = braced(node) && role.lists_code();
        let block = opened.then(|| self.open_a_block(node, holder));
        Group {
            node,
            call: holder.call,
            names: block.as_ref().map_or(holder.names, |block| block.names),
            block: block.map_or(holder.block, |block| block.index),
            depth: holder.depth + 1,
            role,
        }
    }

    fn add(&mut self, call: TextCall, block: usize) -> usize {
        let index = self.text.calls.len();
        self.text.calls.push(call);
        self.text.blocks[block].calls.push(index);
        index
    }

    fn open_a_block(&mut self, node: Node<'t>, holder: &Group<'t>) -> OpenedBlock {
        let index = self.text.blocks.len();
        self.text.blocks.push(TextBlock {
            around: Some(holder.block),
            calls: Vec::new(),
        });
        let nameless = TextCall::new(String::new(), node.start_byte(), Among::Hidden);
        let names = self.add(nameless, index);
        OpenedBlock { index, names }
    }

    fn finished(mut self) -> Text<'t> {
        for word in &self.text.words {
            match word.way {
                Way::Called => {}
                Way::Otherwise => {
                    self.given.insert(compact(self.source.text(word.node)));
                }
            }
        }
        for word in &mut self.text.words {
            let bare = self.given.contains(&compact(self.source.text(word.node)));
            word.way = match bare {
                true => Way::Otherwise,
                false => word.way,
            };
        }
        self.text.calls.iter_mut().for_each(TextCall::settle);
        self.text
    }
}

pub fn text(call: Node<'_>) -> Option<Node<'_>> {
    call.named_children(&mut call.walk())
        .find(|child| child.node_name() == node!(rust "token_tree"))
}

pub fn statement(node: Node<'_>) -> Node<'_> {
    let statement = node
        .parent()
        .filter(|parent| parent.node_name() == node!(rust "expression_statement"));
    statement.unwrap_or(node)
}
