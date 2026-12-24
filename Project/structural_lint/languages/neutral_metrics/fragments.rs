use std::path::Path;
use tree_sitter::Tree;

pub fn reparse(path: &Path, fragment: &str) -> Option<Tree> {
    let Ok(Some(parsed)) = crate::structural_lint::source_parsers::parse(path, fragment) else {
        return None;
    };
    let intact = !parsed.root_node().has_error();
    intact.then_some(parsed)
}
