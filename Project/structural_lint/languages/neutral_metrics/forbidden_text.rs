use crate::structural_lint::rule_identities::{Kind, Measurement, Reference};
use crate::structural_lint::source_reading::{Code, text};
use tree_sitter::Node;

// DECISION: D037
pub fn comment(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let forbidden = crate::structural_lint::source_parsers::reference(text(node, source)).is_none();
    if forbidden {
        output.push(Measurement {
            kind: Kind::Reference(Reference::Comment),
            line: node.start_position().row + 1,
            symbol: "comment".into(),
            actual: 1,
        });
    }
}

pub fn credential(node: Node<'_>, source: Code<'_>, output: &mut Vec<Measurement>) {
    let found = crate::structural_lint::source_parsers::secret(text(node, source));
    if let Some(name) = found {
        output.push(Measurement {
            kind: Kind::Reference(Reference::HardcodedSecret),
            line: node.start_position().row + 1,
            symbol: name.into(),
            actual: 1,
        });
    }
}
