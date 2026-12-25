use super::consumer::{LANGUAGES, LEVEL, configured, consumer, lint};
use crate::tests::write;

const SOURCE: &str = "src/store.rs";
const BARE: &str = "fn load(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}
";
const SWALLOWED: &str = "fn load(path: &Path) -> io::Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(_) => Ok(None),
    }
}
";
const LOGGED: &str = "fn load(path: &Path) -> io::Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) => {
            eprintln!(\"{error}\");
            Ok(None)
        }
    }
}
";
const MISSING: &str = "fn load(path: &Path) -> io::Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
";
const PARSED: &str = "fn level(path: &Path) -> io::Result<Option<Level>> {
    let text = std::fs::read_to_string(path)?;
    Ok(parsed(&text))
}
fn parsed(text: &str) -> Option<Level> {
    let width = text.trim().parse().ok()?;
    Some(Level { width })
}
";
const PARSED_IN_PLACE: &str = "fn level(path: &Path) -> Option<io::Result<u32>> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => return Some(Err(error)),
    };
    let width = text.trim().parse().ok()?;
    Some(Ok(width))
}
";
const OTHERS_FIRST: &str = "fn load(path: &Path) -> io::Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        Err(_) => Ok(None),
    }
}
";

fn findings(kind: &str, source: &str) -> usize {
    let config = configured(kind, LEVEL).replace(LANGUAGES, r#"extensions: [".rs"]"#);
    let (_temp, root) = consumer(&config);
    write(&root, SOURCE, source);
    let (code, findings) = lint(&root);
    let clean = findings.is_empty();
    assert_eq!(code, Some(i32::from(!clean)), "{source}: {findings:?}");
    for finding in &findings {
        assert_eq!(finding["path"].as_str(), Some(SOURCE), "{findings:?}");
        assert_eq!(finding["level"].as_str(), Some("error"), "{findings:?}");
    }
    findings.len()
}

fn reported(kind: &str, source: &str) {
    assert_eq!(findings(kind, source), 1, "{source}");
}

fn clean(source: &str) {
    for kind in ["discarded-result", "silent-error"] {
        assert_eq!(findings(kind, source), 0, "{kind}: {source}");
    }
}

// INVARIANT: I030
#[test]
fn a_lost_result_of_a_file_change_is_a_finding() {
    for change in [
        "std::fs::write(path, text)",
        "std::fs::remove_file(path)",
        "std::fs::rename(path, target)",
        "std::env::set_current_dir(path)",
    ] {
        reported(
            "discarded-result",
            &format!("fn save(path: &Path) {{\n    let _ = {change};\n}}\n"),
        );
        reported(
            "discarded-result",
            &format!("fn save(path: &Path) -> bool {{\n    {change}.is_ok()\n}}\n"),
        );
        clean(&format!(
            "fn save(path: &Path) -> io::Result<()> {{\n    {change}\n}}\n"
        ));
        clean(&format!(
            "fn save(path: &Path) -> io::Result<()> {{\n    {change}?;\n    Ok(())\n}}\n"
        ));
    }
}

// INVARIANT: I031
#[test]
fn a_read_error_is_an_absent_file_only_when_it_says_so() {
    for source in [BARE, SWALLOWED, LOGGED] {
        reported("silent-error", source);
    }
    for source in [MISSING, OTHERS_FIRST, PARSED, PARSED_IN_PLACE] {
        clean(source);
    }
}
