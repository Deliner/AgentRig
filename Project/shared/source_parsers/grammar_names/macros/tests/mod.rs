use super::grammar_check::{Space, spelling};

fn written(grammars: &[&str], space: Space, name: &str) -> Result<String, String> {
    let grammars = grammars.iter().map(|grammar| (*grammar).into()).collect();
    spelling(grammars, space, &format!("{name:?}"))
}

// DECISION: D279
#[test]
fn grammar_names_refuse_a_misspelled_node_or_field_and_name_the_grammar() {
    assert_eq!(
        written(&["rust"], Space::Node, "closure_expressionq"),
        Err("unknown node name \"closure_expressionq\" in the rust grammar".into())
    );
    assert_eq!(
        written(&["rust"], Space::Field, "functionq"),
        Err("unknown field name \"functionq\" in the rust grammar".into())
    );
    assert!(written(&["rust"], Space::Node, "=>>").is_err());
    assert!(written(&["rust"], Space::Node, "=>").is_ok());
}

#[test]
fn grammar_names_accept_a_name_only_for_the_grammars_that_have_it() {
    assert!(written(&["python"], Space::Node, "function_definition").is_ok());
    assert!(written(&["rust"], Space::Node, "function_item").is_ok());
    assert!(written(&["rust"], Space::Node, "function_definition").is_err());
    assert!(written(&["python"], Space::Node, "function_item").is_err());
    assert!(written(&["rust", "python"], Space::Node, "function_item").is_err());
    assert!(written(&[], Space::Node, "function_item").is_err());
    assert!(written(&[], Space::Node, "comment").is_err());
    assert!(written(&[], Space::Field, "name").is_ok());
}
