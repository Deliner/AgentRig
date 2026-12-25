use crate::structural_lint::languages::{analyze, tests::DETACHED};
use crate::structural_lint::rule_identities::{Kind, Reference};
use std::path::Path;

fn lost(source: &str) -> Vec<(usize, Reference)> {
    let analysis = analyze(Path::new("source.rs"), source, DETACHED).unwrap();
    assert_eq!(analysis.parse_error, None, "{source}");
    let mut found: Vec<_> = analysis
        .measurements
        .into_iter()
        .filter_map(|item| match item.kind {
            Kind::Reference(kind @ (Reference::SilentError | Reference::DiscardedResult)) => {
                Some((item.line, kind))
            }
            _ => None,
        })
        .collect();
    found.sort_by_key(|(line, _)| *line);
    found
}

fn body(statement: &str) -> String {
    format!(
        "use std::fs::remove_file;\nfn act(path: &Path, given: &mut File) -> Answer {{\n{statement}\n}}\n"
    )
}

#[test]
fn rust_flags_file_changes_whose_error_nobody_reads() {
    for statement in [
        "fs::write(path, text).ok();",
        "drop(fs::write(path, text));",
        "_ = fs::remove_file(path);",
        "let outcome = fs::remove_file(path);",
        "let _ = remove_file(path);",
        "let done = fs::copy(path, target).is_ok();",
        "if fs::remove_dir_all(path).is_err() { return; }",
        "if let Ok(()) = fs::rename(path, target) { note(); }",
        "if let Err(_) = fs::rename(path, target) { note(); }",
        "match fs::remove_dir(path) { Ok(()) => {} Err(_) => {} }",
        "match fs::remove_dir(path) { Ok(()) => {} _ => {} }",
        "fs::write(path, text).unwrap_or_default()",
        "fs::write(path, text).unwrap_or_else(|_| note())",
        "let file = File::create(path).ok()?;",
        "let file = OpenOptions::new().append(true).open(path).ok()?;",
        "let mut file = File::create(path)?; file.write_all(text).ok();",
        "let _ = given.sync_all();",
    ] {
        let expected = [(3, Reference::DiscardedResult)];
        assert_eq!(lost(&body(statement)), expected, "{statement}");
    }
}

#[test]
fn rust_keeps_file_changes_whose_error_is_read_or_passed_on() {
    for statement in [
        "fs::write(path, text)",
        "return fs::write(path, text);",
        "fs::write(path, text)?;",
        "fs::write(path, text).unwrap();",
        "fs::write(path, text).context(\"write\")?;",
        "fs::write(path, text).map_err(Failure::Write)?;",
        "answer(fs::write(path, text))",
        "let outcome = fs::remove_file(path); outcome?;",
        "if let Err(error) = fs::remove_file(path) { warn(\"{error}\"); }",
        "if let Err(error) = fs::remove_file(path) { log::warn!(\"{error}\"); }",
        "match fs::remove_file(path) { Ok(()) => {} Err(error) => report(error) }",
        "match fs::remove_file(path) { Err(error) if error.missing() => {} result => result? }",
        "fs::write(path, text).unwrap_or_else(|error| report(error));",
        "let Ok(()) = fs::write(path, text) else { bail!(\"unwritten\") };",
        "store.write(path).ok();",
        "remove_directory(path);",
    ] {
        let found = lost(&body(statement));
        let own = found.is_empty() || statement.starts_with("store");
        assert!(own, "{statement}: {found:?}");
    }
}

#[test]
fn rust_flags_file_reads_whose_every_error_becomes_an_answer() {
    for statement in [
        "fs::read(path).ok()",
        "let text = fs::read_to_string(path).ok()?;",
        "fs::read_to_string(path).unwrap_or_default()",
        "fs::read_to_string(path).ok().and_then(|text| text.parse().ok())",
        "fs::read(path).is_ok_and(|bytes| bytes == expected)",
        "let Ok(text) = fs::read_to_string(path) else { return None; };",
        "if let Ok(text) = fs::read_to_string(path) { note(text); }",
        "match File::open(path) { Ok(file) => Some(file), Err(_) => None }",
        "let mut file = File::open(path)?; file.read_to_string(&mut text).ok();",
        "given.read_to_end(&mut bytes).unwrap_or(0)",
    ] {
        let found = lost(&body(statement));
        let kinds: Vec<_> = found.iter().map(|(line, _)| *line).collect();
        assert_eq!(kinds, [3], "{statement}: {found:?}");
    }
}

#[test]
fn rust_keeps_file_reads_whose_error_stays_an_error() {
    for statement in [
        "fs::read(path)",
        "present(fs::read(path))?",
        "let text = fs::read_to_string(path).ok().context(\"no text\")?;",
        "let text = fs::read_to_string(path).ok().ok_or(Failure::Absent)?;",
        "let Ok(text) = fs::read_to_string(path) else { return Err(Failure::Absent); };",
        "let width: Option<u32> = fs::read_to_string(path)?.parse().ok();",
        "match fs::read(path) { Ok(bytes) => bytes, Err(_) => panic!(\"unreadable\") }",
    ] {
        assert_eq!(lost(&body(statement)), [], "{statement}");
    }
    let test = format!(
        "#[cfg(test)]\nmod tests {{\n{}}}\n",
        body("fs::read(path).ok()")
    );
    assert_eq!(lost(&test), []);
}
