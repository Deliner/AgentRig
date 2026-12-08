pub use name_macros::{field, node};
use std::fmt;
use tree_sitter::Node;

// DECISION: D279
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeName(pub &'static str);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldName(pub &'static str);

impl fmt::Display for NodeName {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(name) = self;
        output.write_str(name)
    }
}

pub trait Syntax<'tree> {
    fn node_name(&self) -> NodeName;
    fn field(&self, name: FieldName) -> Option<Node<'tree>>;
    fn fields(&self, name: FieldName) -> Vec<Node<'tree>>;
}

impl<'tree> Syntax<'tree> for Node<'tree> {
    fn node_name(&self) -> NodeName {
        NodeName(self.kind())
    }

    fn field(&self, name: FieldName) -> Option<Node<'tree>> {
        let FieldName(name) = name;
        self.child_by_field_name(name)
    }

    fn fields(&self, name: FieldName) -> Vec<Node<'tree>> {
        let FieldName(name) = name;
        self.children_by_field_name(name, &mut self.walk())
            .collect()
    }
}
