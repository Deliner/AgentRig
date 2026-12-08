#[cfg(test)]
mod tests;

use proc_macro::{TokenStream, TokenTree};
use tree_sitter::Language;

const GRAMMARS: [&str; 3] = ["rust", "python", "bash"];

#[derive(Clone, Copy)]
enum Space {
    Node,
    Field,
}

// DECISION: D279
#[proc_macro]
pub fn node(input: TokenStream) -> TokenStream {
    checked(input, Space::Node)
}

#[proc_macro]
pub fn field(input: TokenStream) -> TokenStream {
    checked(input, Space::Field)
}

fn checked(input: TokenStream, space: Space) -> TokenStream {
    let mut grammars = Vec::new();
    let mut literal = None;
    for token in input {
        match token {
            TokenTree::Ident(ident) if literal.is_none() => grammars.push(ident.to_string()),
            TokenTree::Literal(name) if literal.is_none() => literal = Some(name.to_string()),
            other @ (TokenTree::Group(_)
            | TokenTree::Ident(_)
            | TokenTree::Punct(_)
            | TokenTree::Literal(_)) => {
                return refused(&format!("unexpected {other} in a grammar name"));
            }
        }
    }
    let Some(literal) = literal else {
        return refused("expected a grammar name written as a string");
    };
    let spelled = spelling(grammars, space, &literal)
        .and_then(|output| output.parse().map_err(|error| format!("{error}")));
    match spelled {
        Ok(tokens) => tokens,
        Err(message) => refused(&message),
    }
}

fn spelling(mut grammars: Vec<String>, space: Space, literal: &str) -> Result<String, String> {
    let unnamed = grammars.is_empty();
    if unnamed {
        grammars = GRAMMARS.map(String::from).into();
    }
    let (word, shape) = match space {
        Space::Node => ("node", "NodeName"),
        Space::Field => ("field", "FieldName"),
    };
    for grammar in &grammars {
        let Some(language) = language(grammar) else {
            return Err(format!("unknown grammar {grammar}"));
        };
        let unknown = !names(&language, space)
            .iter()
            .any(|name| format!("{name:?}") == literal);
        if unknown {
            return Err(format!(
                "unknown {word} name {literal} in the {grammar} grammar"
            ));
        }
    }
    Ok(format!("::grammar_names::{shape}({literal})"))
}

fn language(grammar: &str) -> Option<Language> {
    match grammar {
        "rust" => Some(tree_sitter_rust::LANGUAGE.into()),
        "python" => Some(tree_sitter_python::LANGUAGE.into()),
        "bash" => Some(tree_sitter_bash::LANGUAGE.into()),
        _ => None,
    }
}

fn names(language: &Language, space: Space) -> Vec<&'static str> {
    match space {
        Space::Node => (0..=u16::MAX)
            .take(language.node_kind_count())
            .filter(|id| language.node_kind_is_visible(*id))
            .filter_map(|id| language.node_kind_for_id(id))
            .chain(["ERROR"])
            .collect(),
        Space::Field => (1..=u16::MAX)
            .take(language.field_count())
            .filter_map(|id| language.field_name_for_id(id))
            .collect(),
    }
}

fn refused(message: &str) -> TokenStream {
    format!("compile_error!({message:?})")
        .parse()
        .unwrap_or_default()
}
