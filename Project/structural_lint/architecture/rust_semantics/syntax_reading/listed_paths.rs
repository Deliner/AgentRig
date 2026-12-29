use super::macro_words::MacroWords;
use syntax::{SyntaxKind, SyntaxToken};

pub struct WrittenPath<'w> {
    pub before_list: String,
    pub words: &'w [SyntaxToken],
    pub end: usize,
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

pub fn written_paths(words: &MacroWords) -> Vec<WrittenPath<'_>> {
    let mut reader = Reader {
        words,
        open: Vec::new(),
        before_brace: None,
    };
    let mut paths = Vec::new();
    let mut at = 0;
    while at < words.len() {
        match words.path_at(at) {
            Some(path) => {
                paths.extend(reader.path(path, at));
                at += path.len();
            }
            None => {
                reader.pass(at);
                at += 1;
            }
        }
    }
    paths
}

impl<'w> Reader<'w> {
    fn path(&mut self, path: &'w [SyntaxToken], start: usize) -> Option<WrittenPath<'w>> {
        let around = self.open.last().cloned().unwrap_or(Around::Code);
        let (before_list, named) = match around {
            Around::Code if self.words.is_global(start) => ("::".to_owned(), true),
            Around::Code => (String::new(), true),
            Around::ListOf(list) => (list, self.words.names_in_a_list(start)),
            Around::ListOfUnknown => return None,
        };
        let end = start + path.len();
        let opens_a_list = self.words.opens_a_list(end);
        if opens_a_list {
            let path = String::from_iter(path.iter().map(SyntaxToken::text));
            self.before_brace = Some(format!("{before_list}{path}::"));
        }
        named.then_some(WrittenPath {
            before_list,
            words: path,
            end,
        })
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
