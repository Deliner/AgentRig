use super::macro_rule::{GivenWord, MacroBody, MacroCall, MacroRule, MadeName};
use std::collections::{HashMap, HashSet};

#[derive(PartialEq, Eq, Hash)]
struct Given {
    path: String,
    name: String,
    depth: usize,
}

struct Handed {
    path: String,
    word: GivenWord,
}

// DECISION: D105
#[derive(Default)]
struct Following {
    known: HashMap<Given, GivenWord>,
    pending: Vec<Handed>,
}

impl Following {
    fn hand(&mut self, path: &str, word: GivenWord) {
        let given = Given {
            path: path.to_owned(),
            name: word.name.clone(),
            depth: word.position.depth,
        };
        let known = self.known.get(&given);
        let joined = known.map_or_else(|| word.clone(), |known| known.joined(&word));
        let fresh = known != Some(&joined);
        if fresh {
            self.pending.push(Handed {
                path: path.to_owned(),
                word: joined.clone(),
            });
            self.known.insert(given, joined);
        }
    }

    fn fill(&mut self, rule: &MacroRule, word: &GivenWord) -> Vec<MadeName> {
        let mut made = Vec::new();
        for place in rule.places.iter().filter(|place| place.takes(word)) {
            for text in &rule.texts {
                let names = text.names.iter();
                let names = names.filter(|name| name.called(&place.variable));
                made.extend(names.map(|name| name.filled(&word.name)));
                let given = text.words.iter();
                for given in given.filter(|given| given.name == place.variable) {
                    self.hand(&text.path, given.filled(place, word));
                }
            }
        }
        made
    }
}

// DECISION: D105
pub fn made_names<'b>(
    call: &MacroCall,
    bodies: impl Fn(&str) -> Vec<&'b MacroBody>,
) -> Vec<MadeName> {
    let mut made = call.names.clone();
    let mut following = Following::default();
    let mut opened = HashSet::new();
    let mut texts = vec![call];
    while let Some(text) = texts.pop() {
        for word in text.words.iter().filter(|word| word.written()) {
            following.hand(&text.path, word.clone());
        }
        let fresh = opened.insert(text.path.as_str());
        let called = match fresh {
            true => bodies(&text.path),
            false => Vec::new(),
        };
        let rules = called.into_iter().flat_map(|body| &body.rules);
        for inner in rules.flat_map(|rule| &rule.texts) {
            let own = inner.names.iter().filter(|name| name.written());
            made.extend(own.cloned());
            texts.push(inner);
        }
    }
    while let Some(Handed { path, word }) = following.pending.pop() {
        let called = bodies(&path);
        let guessed = called.is_empty() && word.likely;
        made.extend(guessed.then(|| word.guessed()));
        for rule in called.into_iter().flat_map(|body| &body.rules) {
            made.extend(following.fill(rule, &word));
        }
    }
    made
}
