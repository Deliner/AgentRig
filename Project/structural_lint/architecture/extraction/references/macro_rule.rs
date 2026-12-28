use super::namespace::Namespace;
use std::{cmp::Reverse, ops::Range};

const DEEPEST: usize = 8;

// DECISION: D105
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Sign {
    Edge,
    Anything,
    Token(String),
}

impl Sign {
    fn anything(&self) -> bool {
        match self {
            Self::Anything => true,
            Self::Edge | Self::Token(_) => false,
        }
    }
}

// DECISION: D105
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Signs(pub Vec<Sign>);

impl Signs {
    fn meet(&self, other: &Self) -> bool {
        let free = self.0.iter().chain(&other.0).any(Sign::anything);
        free || self.0.iter().any(|sign| other.0.contains(sign))
    }

    fn joined(&self, other: &Self) -> Self {
        let new = other.0.iter().filter(|sign| !self.0.contains(sign));
        Self(self.0.iter().chain(new).cloned().collect())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Position {
    pub before: Signs,
    pub after: Signs,
    pub depth: usize,
}

impl Position {
    fn beside(&self, other: &Self) -> bool {
        let level = self.depth == other.depth;
        level && self.before.meet(&other.before) && self.after.meet(&other.after)
    }

    fn joined(&self, other: &Self) -> Self {
        Self {
            before: self.before.joined(&other.before),
            after: self.after.joined(&other.after),
            depth: other.depth,
        }
    }
}

// DECISION: D105
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Made {
    Type,
    Value,
    Either,
    Variant,
    Local,
    Inside,
    Likely,
}

impl Made {
    pub fn gives(self, namespace: Namespace) -> bool {
        match self {
            Self::Type => namespace.holds_types(),
            Self::Value | Self::Local => namespace.holds_values(),
            Self::Either | Self::Likely => true,
            Self::Variant | Self::Inside => false,
        }
    }

    pub fn everywhere(self) -> bool {
        match self {
            Self::Type | Self::Value | Self::Either => true,
            Self::Variant | Self::Local | Self::Inside | Self::Likely => false,
        }
    }

    pub fn gives_inside(self, namespace: Namespace) -> bool {
        match self {
            Self::Inside => namespace.holds_values(),
            Self::Type
            | Self::Value
            | Self::Either
            | Self::Variant
            | Self::Local
            | Self::Likely => self.gives(namespace),
        }
    }

    pub fn varies(self) -> bool {
        match self {
            Self::Variant => true,
            Self::Type | Self::Value | Self::Either | Self::Local | Self::Inside | Self::Likely => {
                false
            }
        }
    }

    pub fn leaves_a_block(self) -> bool {
        match self {
            Self::Type | Self::Value | Self::Either | Self::Variant | Self::Likely => true,
            Self::Local | Self::Inside => false,
        }
    }

    pub fn guessed(self) -> bool {
        match self {
            Self::Likely => true,
            Self::Type
            | Self::Value
            | Self::Either
            | Self::Variant
            | Self::Local
            | Self::Inside => false,
        }
    }

    pub fn within_a_block(self) -> Self {
        match self {
            Self::Inside => Self::Local,
            Self::Type
            | Self::Value
            | Self::Either
            | Self::Variant
            | Self::Local
            | Self::Likely => self,
        }
    }

    fn seen_outside_a_rule(self) -> bool {
        match self {
            Self::Type | Self::Value | Self::Either | Self::Variant => true,
            Self::Local | Self::Inside | Self::Likely => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MadeName {
    pub name: String,
    pub made: Made,
}

impl MadeName {
    pub fn called(&self, name: &str) -> bool {
        self.name.rsplit("::").next() == Some(name)
    }

    pub(super) fn written(&self) -> bool {
        let last = self.name.rsplit("::").next().unwrap_or(&self.name);
        self.made.seen_outside_a_rule() && !last.starts_with('$')
    }

    pub(super) fn filled(&self, name: &str) -> Self {
        let made = self.made;
        let name = match self.name.rsplit_once("::") {
            Some((owner, _)) => format!("{owner}::{name}"),
            None => name.to_owned(),
        };
        Self { name, made }
    }
}

// DECISION: D105
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct GivenWord {
    pub name: String,
    pub position: Position,
    pub likely: bool,
}

impl GivenWord {
    pub(super) fn written(&self) -> bool {
        !self.name.starts_with('$')
    }

    pub(super) fn guessed(&self) -> MadeName {
        MadeName {
            name: self.name.clone(),
            made: Made::Likely,
        }
    }

    pub(super) fn joined(&self, other: &Self) -> Self {
        Self {
            name: other.name.clone(),
            position: self.position.joined(&other.position),
            likely: self.likely | other.likely,
        }
    }

    pub(super) fn filled(&self, place: &Place, word: &Self) -> Self {
        let name = word.name.clone();
        match place.fragment {
            Fragment::Name => Self {
                name,
                ..self.clone()
            },
            Fragment::Tokens => {
                let below = word.position.depth.saturating_sub(place.position.depth);
                let depth = (self.position.depth + below).min(DEEPEST);
                let position = word.position.joined(&self.position);
                Self {
                    name,
                    position: Position { depth, ..position },
                    likely: word.likely,
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct MacroCall {
    pub path: String,
    pub at: usize,
    pub names: Vec<MadeName>,
    pub words: Vec<GivenWord>,
}

impl MacroCall {
    pub fn about(&self, name: &str) -> Self {
        let names = self.names.iter().filter(|made| made.called(name));
        let words = self.words.iter().filter(|word| word.name == name);
        Self {
            path: self.path.clone(),
            at: self.at,
            names: names.cloned().collect(),
            words: words.cloned().collect(),
        }
    }
}

#[derive(Debug)]
pub struct PlacedCall {
    pub scope: Vec<String>,
    pub call: MacroCall,
}

#[derive(Clone, Copy, Debug)]
pub enum Fragment {
    Name,
    Tokens,
}

#[derive(Debug)]
pub struct Place {
    pub variable: String,
    pub fragment: Fragment,
    pub position: Position,
}

impl Place {
    pub(super) fn takes(&self, word: &GivenWord) -> bool {
        let beside = self.position.beside(&word.position);
        match self.fragment {
            Fragment::Name => beside,
            Fragment::Tokens => beside || word.position.depth > self.position.depth,
        }
    }
}

#[derive(Debug)]
pub struct MacroRule {
    pub places: Vec<Place>,
    pub texts: Vec<MacroCall>,
}

#[derive(Debug)]
pub struct MacroBody {
    pub name: String,
    pub visible: Range<usize>,
    pub conditional: bool,
    pub rules: Vec<MacroRule>,
}

impl MacroBody {
    // DECISION: D105
    pub fn known_at<'b>(bodies: &'b [Self], path: &str, at: usize) -> Vec<&'b Self> {
        let known = bodies.iter().filter(|body| {
            let named = body.name == path;
            named && body.visible.contains(&at)
        });
        let mut known = Vec::from_iter(known);
        known.sort_by_key(|body| Reverse(body.visible.start));
        let sure = known.iter().position(|body| !body.conditional);
        known.truncate(sure.map_or(known.len(), |last| last + 1));
        known
    }
}
