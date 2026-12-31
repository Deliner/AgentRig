use super::macro_words::MacroWords;
use syntax::{SyntaxKind, SyntaxToken};

#[derive(Clone, Copy)]
pub enum Opens {
    Everything,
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
    ListOf(String),
    ListOfUnknown,
}

struct Reader<'w> {
    words: &'w MacroWords,
    open: Vec<Around>,
    before_brace: Option<String>,
}

pub fn written_paths(words: &MacroWords) -> Vec<WrittenPath> {
    let mut reader = Reader {
        words,
        open: Vec::new(),
        before_brace: None,
    };
    let mut paths = Vec::new();
    for at in 0..words.len() {
        match words.path_at(at) {
            Some(places) => paths.extend(reader.path(&places)),
            None => reader.pass(at),
        }
    }
    paths
}

impl Reader<'_> {
    fn path(&mut self, places: &[usize]) -> Option<WrittenPath> {
        let (start, last) = (*places.first()?, *places.last()?);
        let around = self.open.last().cloned().unwrap_or(Around::Code);
        let (before_list, named) = match around {
            Around::Code if self.words.is_global(start) => ("::".to_owned(), true),
            Around::Code => (String::new(), true),
            Around::ListOf(list) => (list, self.words.names_in_a_list(start)),
            Around::ListOfUnknown => return None,
        };
        let end = last + 1;
        let path = WrittenPath {
            opens: match self.words.opens_everything(end) {
                true => Opens::Everything,
                false => Opens::NamedItems,
            },
            before_list,
            words: self.words.words(places),
            end,
        };
        let opens_a_list = self.words.opens_a_list(end);
        if opens_a_list {
            self.before_brace = Some(format!("{}::", path.text()));
        }
        named.then_some(path)
    }

    fn pass(&mut self, at: usize) {
        match self.words.kind(at) {
            Some(SyntaxKind::L_CURLY) => {
                let path = self.before_brace.take().map(Around::ListOf);
                let list = self.words.follows_colons(at);
                self.open.push(match list {
                    true => path.unwrap_or(Around::ListOfUnknown),
                    false => Around::Code,
                });
            }
            Some(SyntaxKind::R_CURLY) => {
                self.open.pop();
            }
            _ => {}
        }
    }
}

fn joined(words: &[SyntaxToken]) -> String {
    let words = Vec::from_iter(words.iter().map(SyntaxToken::text));
    words.join("::")
}
