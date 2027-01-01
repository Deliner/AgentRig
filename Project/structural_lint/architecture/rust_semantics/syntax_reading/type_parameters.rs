use super::macro_words::{MacroWords, written};
use syntax::{NodeOrToken, SyntaxKind, SyntaxNode};

const OWNERS: [&str; 6] = ["enum", "fn", "struct", "trait", "type", "union"];

pub(super) fn type_parameters(group: &SyntaxNode) -> Vec<String> {
    let tokens = group.children_with_tokens();
    let tokens = tokens.filter_map(NodeOrToken::into_token);
    let words = MacroWords::from_tokens(tokens.filter(written).collect());
    let lists = (0..words.len()).filter(|at| words.opens_parameters(*at));
    lists.flat_map(|open| words.parameters(open)).collect()
}

impl MacroWords {
    fn opens_parameters(&self, at: usize) -> bool {
        let back = |steps: usize| self.word(at.checked_sub(steps)?);
        let owner = match (back(1), back(2)) {
            (Some("impl"), _) => true,
            (_, Some("#" | "$")) => back(3).is_some_and(|owner| OWNERS.contains(&owner)),
            (_, owner) => owner.is_some_and(|owner| OWNERS.contains(&owner)),
        };
        owner && self.kind(at) == Some(SyntaxKind::L_ANGLE)
    }

    fn parameters(&self, open: usize) -> Vec<String> {
        let mut depth = 0;
        let mut names = Vec::new();
        for at in open..self.len() {
            let begins = matches!(
                at.checked_sub(1).and_then(|before| self.kind(before)),
                Some(SyntaxKind::L_ANGLE | SyntaxKind::COMMA | SyntaxKind::CONST_KW)
            );
            let named = depth == 1 && begins && self.kind(at) == Some(SyntaxKind::IDENT);
            if named {
                names.extend(self.word(at).map(str::to_owned));
            }
            depth -= self.angle(at);
            let closed = depth == 0;
            if closed {
                break;
            }
        }
        names
    }
}
