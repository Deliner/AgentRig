use super::macro_words::MacroWords;
use std::collections::HashSet;
use syntax::{SyntaxKind, SyntaxToken};

const UNNAMED: [&str; 3] = ["crate", "$crate", "super"];

#[derive(Clone, Copy)]
pub enum Opens {
    Everything,
    ItsOwnName,
    NamedItems,
}

pub struct WrittenPath {
    pub opens: Opens,
    pub before_list: String,
    pub words: Vec<SyntaxToken>,
    pub end: usize,
}

impl WrittenPath {
    pub fn text(&self) -> String {
        self.before_list.clone() + &joined(&self.words)
    }
}

#[derive(Clone)]
enum Around {
    Code,
    ListOf { before_list: String, lead: usize },
    ListOfUnknown,
}

struct Reader<'w> {
    words: &'w MacroWords,
    paths: Vec<WrittenPath>,
    only_lead: HashSet<usize>,
    open: Vec<Around>,
    before_brace: Option<Around>,
}

pub fn written_paths(words: &MacroWords) -> Vec<WrittenPath> {
    let mut reader = Reader {
        words,
        paths: Vec::new(),
        only_lead: HashSet::new(),
        open: Vec::new(),
        before_brace: None,
    };
    for at in 0..words.len() {
        match words.path_at(at) {
            Some(places) => reader.path(&places),
            None => reader.pass(at),
        }
    }
    let Reader {
        paths, only_lead, ..
    } = reader;
    let paths = paths.into_iter().enumerate();
    let paths = paths.filter(|(at, _)| !only_lead.contains(at));
    paths.map(|(_, path)| path).collect()
}

impl Reader<'_> {
    fn path(&mut self, places: &[usize]) {
        let (Some(&start), Some(&last)) = (places.first(), places.last()) else {
            return;
        };
        let around = self.open.last().cloned().unwrap_or(Around::Code);
        let before_list = match around {
            Around::Code if self.words.is_global(start) => "::".to_owned(),
            Around::Code => String::new(),
            Around::ListOf { before_list, .. } if self.words.names_in_a_list(start) => before_list,
            Around::ListOf { lead, .. } => {
                let itself = self.words.kind(start) == Some(SyntaxKind::SELF_KW);
                if itself {
                    self.only_lead.remove(&lead);
                    self.paths[lead].opens = Opens::ItsOwnName;
                }
                return;
            }
            Around::ListOfUnknown => return,
        };
        let end = last + 1;
        let path = WrittenPath {
            opens: self.opens(places, end),
            before_list,
            words: self.words.words(places),
            end,
        };
        let opens_a_list = self.words.opens_a_list(end);
        if opens_a_list {
            let lead = self.paths.len();
            self.only_lead.insert(lead);
            self.before_brace = Some(Around::ListOf {
                before_list: format!("{}::", path.text()),
                lead,
            });
        }
        self.paths.push(path);
    }

    fn opens(&self, places: &[usize], end: usize) -> Opens {
        let mut words = self.words.words(places).into_iter();
        let names_nothing = words.all(|word| UNNAMED.contains(&word.text()));
        match self.words.kind(end) {
            _ if self.words.opens_everything(end) => Opens::Everything,
            Some(SyntaxKind::AS_KW) if names_nothing => Opens::ItsOwnName,
            _ => Opens::NamedItems,
        }
    }

    fn pass(&mut self, at: usize) {
        match self.words.kind(at) {
            Some(SyntaxKind::L_CURLY) => {
                let list = self.words.follows_colons(at);
                let around = match list {
                    true => self.before_brace.take().unwrap_or(Around::ListOfUnknown),
                    false => self.open.last().cloned().unwrap_or(Around::Code),
                };
                self.open.push(around);
            }
            Some(SyntaxKind::R_CURLY) => {
                self.open.pop();
            }
            Some(SyntaxKind::STAR) => self.whole_list(at, Opens::Everything),
            Some(SyntaxKind::DOLLAR | SyntaxKind::POUND) => {
                self.whole_list(at, Opens::NamedItems);
            }
            _ => {}
        }
    }

    fn whole_list(&mut self, at: usize, opens: Opens) {
        let Some(Around::ListOf { lead, .. }) = self.open.last() else {
            return;
        };
        let of_an_entry = self.words.follows_colons(at);
        if of_an_entry {
            return;
        }
        self.only_lead.remove(lead);
        if let Opens::Everything = opens {
            self.paths[*lead].opens = opens;
        }
    }
}

fn joined(words: &[SyntaxToken]) -> String {
    let words = Vec::from_iter(words.iter().map(SyntaxToken::text));
    words.join("::")
}
