use super::rules::{places, visible};
use super::text::{Held, Text, TextBlock, TextCall, TextWord, statement};
use crate::structural_lint::architecture::extraction::references::{
    BlockNames, MacroBody, MacroCall, MacroRule, Namespace, PlacedCall, References, Source,
    made_names,
};
use crate::structural_lint::architecture::extraction::rust::syntax::{
    ScopeKind, compact, conditions, opened_scope, scope,
};
use grammar_names::{Syntax, field, node};
use std::{
    collections::{HashMap, HashSet},
    iter::successors,
    ops::Range,
};
use tree_sitter::Node;

pub struct MadeHere {
    pub name: String,
    pub seen: Range<usize>,
}

struct Listed {
    call: usize,
    end: usize,
    owner: Range<usize>,
}

// DECISION: D105
#[derive(Default)]
pub struct FileTexts {
    calls: Vec<TextCall>,
    blocks: Vec<TextBlock>,
    listed: Vec<Listed>,
    in_blocks: HashMap<usize, Vec<usize>>,
    in_modules: Vec<PlacedCall>,
    bodies: Vec<MacroBody>,
}

impl FileTexts {
    pub fn read<'t>(
        &mut self,
        source: &Source<'_>,
        node: Node<'t>,
        wanted: &dyn Fn(&str) -> bool,
    ) -> Vec<TextWord<'t>> {
        match node.node_name() {
            node!(rust "macro_invocation") => {
                let first = self.calls.len();
                let text = Text::of_a_call(source, node, wanted);
                let words = text.map_or_else(Vec::new, |text| self.store(text));
                self.list(source, node, first);
                words
            }
            node!(rust "macro_definition") => self.define(source, node, wanted),
            _ => Vec::new(),
        }
    }

    fn store<'t>(&mut self, text: Text<'t>) -> Vec<TextWord<'t>> {
        let first = self.calls.len();
        let outermost = self.blocks.len();
        self.calls.extend(text.calls.into_iter().map(|call| {
            let holder = call.holder.map(|holder| holder + first);
            TextCall { holder, ..call }
        }));
        let blocks = text.blocks.into_iter();
        self.blocks
            .extend(blocks.map(|TextBlock { around, calls }| TextBlock {
                around: around.map(|around| around + outermost),
                calls: calls.into_iter().map(|call| call + first).collect(),
            }));
        let words = text.words.into_iter().map(|word| {
            let held = Held {
                call: word.held.call + first,
                block: word.held.block + outermost,
                ..word.held
            };
            TextWord { held, ..word }
        });
        words.collect()
    }

    fn list(&mut self, source: &Source<'_>, node: Node<'_>, first: usize) {
        let whole = statement(node);
        let Some(owner) = whole.parent() else {
            return;
        };
        let Some(kind) = opened_scope(owner) else {
            return;
        };
        for (call, text) in self.calls.iter().enumerate().skip(first) {
            let hidden = text.among.hidden();
            if hidden {
                continue;
            }
            self.listed.push(Listed {
                call,
                end: whole.end_byte(),
                owner: owner.byte_range(),
            });
            match kind {
                ScopeKind::Block => self.in_blocks.entry(owner.id()).or_default().push(call),
                ScopeKind::Module => self.in_modules.push(PlacedCall {
                    scope: scope(source, node),
                    call: text.call.clone(),
                }),
            }
        }
    }

    fn define<'t>(
        &mut self,
        source: &Source<'_>,
        node: Node<'t>,
        wanted: &dyn Fn(&str) -> bool,
    ) -> Vec<TextWord<'t>> {
        let mut words = Vec::new();
        let mut rules = Vec::new();
        for rule in node.named_children(&mut node.walk()) {
            let pattern = rule.field(field!(rust "left"));
            let body = rule.field(field!(rust "right"));
            let Some(body) = body else {
                continue;
            };
            let text = Text::of_a_rule(source, body, wanted);
            let texts = text.calls.iter().filter(|text| !text.among.hidden());
            rules.push(MacroRule {
                places: pattern.map_or_else(Vec::new, |pattern| places(source, pattern)),
                texts: texts.map(|text| text.call.clone()).collect(),
            });
            words.extend(self.store(text));
        }
        let name = node.field(field!(rust "name"));
        self.bodies.extend(name.map(|name| MacroBody {
            name: compact(source.text(name)),
            visible: visible(node),
            conditional: !conditions(source, node).is_empty(),
            rules,
        }));
        words
    }

    pub fn recorded(self, output: &mut References) {
        output.macro_calls = self.in_modules;
        output.macro_bodies = self.bodies;
    }

    // DECISION: D105
    pub fn holding(&self, word: Held, name: &str) -> Vec<MacroCall> {
        let holders = successors(Some(word.call), |call| self.calls[*call].holder);
        let calls = holders.map(|call| {
            let mut call = self.calls[call].call.about(name);
            for given in &mut call.words {
                given.likely = word.likely;
            }
            call
        });
        calls.collect()
    }

    // DECISION: D105
    pub fn around(&self, word: Held, name: &str) -> Vec<BlockNames> {
        let blocks = successors(Some(word.block), |block| self.blocks[*block].around);
        let names = blocks.map(|block| {
            let calls = self.blocks[block].calls.iter();
            BlockNames {
                calls: calls
                    .map(|call| self.calls[*call].call.about(name))
                    .collect(),
                lines: Vec::new(),
            }
        });
        names.filter(|block| !block.calls.is_empty()).collect()
    }

    // DECISION: D105
    pub fn listed_in(&self, owner: Node<'_>, name: &str) -> Vec<MacroCall> {
        let listed = self.in_blocks.get(&owner.id()).into_iter().flatten();
        let mut calls = Vec::from_iter(listed.map(|call| self.calls[*call].call.about(name)));
        calls.sort_by_key(|call| call.at);
        let mut seen = HashSet::new();
        calls.retain(|call| {
            let MacroCall {
                path, names, words, ..
            } = call.clone();
            seen.insert((path, names, words))
        });
        calls
    }

    // DECISION: D105
    pub fn values_made(&self) -> Vec<MadeHere> {
        let made = self.listed.iter().flat_map(|Listed { call, end, owner }| {
            let call = &self.calls[*call].call;
            let made = made_names(call, |path| {
                MacroBody::known_at(&self.bodies, path, call.at)
            });
            let sure = made.into_iter().filter(|name| {
                let value = name.made.gives(Namespace::Values);
                value && !name.made.guessed()
            });
            sure.map(|name| {
                let start = match name.made.everywhere() {
                    true => owner.start + 1,
                    false => *end,
                };
                MadeHere {
                    name: name.name,
                    seen: start..owner.end,
                }
            })
        });
        made.collect()
    }
}
