use super::file_outcome::{body, lost};
use crate::structural_lint::rule_identities::Reference;

#[test]
fn rust_flags_another_way_that_succeeds_without_acting() {
    for way in [
        "Ok(())",
        "{ if lenient { return Ok(()); } fs::copy(path, target)?; Ok(()) }",
        "{ writeln!(io::stderr(), \"kept\")?; Ok(()) }",
        "{ fs::create_dir_all(folder)?; Ok(()) }",
        "{ if strict { fs::copy(path, target)?; } Ok(()) }",
        "{ match mode { Mode::Strict => { fs::copy(path, target)?; } Mode::Lenient => {} } Ok(()) }",
        "{ if keep { fs::copy(path, target)?; } else if strict { note(); } else { fs::write(target, text)?; } Ok(()) }",
        "{ if keep { if strict { fs::copy(path, target)?; } } else { fs::write(target, text)?; } Ok(()) }",
        "{ if keep { return Ok(()); } else { fs::write(target, text)?; } Ok(()) }",
    ] {
        let statement = format!("fs::rename(path, target).or_else(|_| {way})");
        let expected = [(3, Reference::DiscardedResult)];
        assert_eq!(lost(&body(&statement)), expected, "{way}");
    }
    for way in [
        "{ fs::copy(path, target)?; fs::remove_file(path)?; Ok(()) }",
        "{ if fs::copy(path, target)? == 0 { note(); } Ok(()) }",
        "{ let mut file = File::create(target)?; file.write_all(text)?; Ok(()) }",
        "{ match mode { Mode::Copy => { fs::copy(path, target)?; Ok(()) } Mode::Stop => Err(failure) } }",
        "{ if ready { fs::copy(path, target)?; return Ok(()); } Err(failure) }",
        "{ if keep { fs::copy(path, target)?; } else { fs::write(target, text)?; } Ok(()) }",
        "{ if keep { fs::copy(path, target)?; } else if strict { return Err(failure); } else { fs::write(target, text)?; } Ok(()) }",
        "{ match mode { Mode::Copy => { fs::copy(path, target)?; } Mode::Clear => fs::write(target, text)?, } Ok(()) }",
    ] {
        let statement = format!("fs::rename(path, target).or_else(|_| {way})");
        assert_eq!(lost(&body(&statement)), [], "{way}");
    }
}

#[test]
fn rust_takes_only_a_whole_demand_of_a_macro_for_a_failure() {
    for demand in [
        "assert!(text.is_some(), \"unreadable\")",
        "anyhow::ensure!(text.is_some())",
    ] {
        let statement = format!("let text = fs::read(path).ok(); {demand};");
        assert_eq!(lost(&body(&statement)), [], "{demand}");
    }
    for demand in [
        "ensure!(text.is_some() || lenient)",
        "assert!(lenient || text.is_some())",
        "assert!(!text.is_some())",
        "assert!(ready, \"{}\", text.is_some())",
        "note!(text.is_some())",
    ] {
        let statement = format!("let text = fs::read(path).ok(); {demand};");
        let expected = [(3, Reference::SilentError)];
        assert_eq!(lost(&body(&statement)), expected, "{demand}");
    }
}

#[test]
fn rust_judges_a_check_of_the_content_by_its_failed_side() {
    for statement in [
        "if !fs::read(path).is_ok_and(|text| text == old) { return Err(Failure::Changed); } Ok(())",
        "if fs::read(path).is_ok_and(|text| text == old) { return Ok(()); } Err(Failure::Changed)",
        "let text = fs::read(path); if !text.is_ok_and(|text| text == old) { return Err(Failure::Changed); } Ok(())",
        "if !fs::read(path).ok().is_some_and(|text| text == old) { return Err(Failure::Changed); } Ok(())",
        "if fs::read(path).ok().is_none_or(|text| text != old) { return Err(Failure::Changed); } Ok(())",
    ] {
        assert_eq!(lost(&body(statement)), [], "{statement}");
    }
    for statement in [
        "if !fs::read(path).is_ok_and(|text| text == old) { return Ok(None); } Ok(Some(old))",
        "if fs::read(path).ok().is_none_or(|text| text != old) { return None; } Some(old)",
        "let same = fs::read(path).ok().is_some_and(|text| text == old);",
    ] {
        let expected = [(3, Reference::SilentError)];
        assert_eq!(lost(&body(statement)), expected, "{statement}");
    }
}

#[test]
fn rust_takes_an_imported_name_for_a_file_call_only_where_the_import_reaches() {
    let copy = "fn act() { copy(from, target).is_ok(); }";
    for (source, found) in [
        (
            format!("use std::io::copy;\n{copy}\nmod tests {{ use std::fs::copy; }}"),
            0,
        ),
        (format!("use std::fs::copy;\nmod inner {{ {copy} }}"), 0),
        (format!("fn other() {{ use std::fs::copy; }}\n{copy}"), 0),
        (format!("use std::fs::copy;\nmod inner {{ use super::wire::copy; {copy} }}"), 0),
        (format!("use std::fs::copy;\nmod inner {{ use super::*; use std::io::copy; {copy} }}"), 0),
        (format!("use std::fs::copy;\nmod inner {{ use super::*; use wire::send as copy; {copy} }}"), 0),
        (format!("use std::fs::copy;\nmod inner {{ use super::*; fn copy() {{}} {copy} }}"), 0),
        ("use std::fs::copy;\nfn act() { use wire::copy; copy(from, target).is_ok(); }".to_owned(), 0),
        (format!("use std::fs::copy as put;\n{copy}"), 0),
        (format!("use std::fs::copy;\nimpl Store {{ fn copy(&self) {{}} {copy} }}"), 1),
        (format!("use std::{{fs::{{self, copy}}, io}};\n{copy}"), 1),
        (format!("use std::fs::copy;\nmod inner {{ use crate::*; {copy} }}"), 0),
        (format!("use std::fs::copy;\nmod inner {{ use crate::{{copy, wire}}; {copy} }}"), 0),
        (format!("use std::fs::copy;\nmod outer {{ mod inner {{ use super::super::copy; {copy} }} }}"), 1),
        ("use std::fs::copy;\nmod inner { fn act() { use super::*; copy(from, target).is_ok(); } }".to_owned(), 1),
        (format!("use std::fs::copy;\n{copy}"), 1),
        (
            format!("use std::fs::copy;\nmod inner {{ use super::*; {copy} }}"),
            1,
        ),
        (
            format!("use std::fs::copy;\nmod inner {{ use super::copy; {copy} }}"),
            1,
        ),
        (
            "fn act() { use std::fs::copy; copy(from, target).is_ok(); }".to_owned(),
            1,
        ),
    ] {
        assert_eq!(lost(&source).len(), found, "{source}");
    }
}

#[test]
fn rust_takes_no_local_name_for_an_imported_file_call() {
    for (function, found) in [
        (
            "fn act(copy: impl Fn(u8) -> Answer) { copy(1).is_ok(); }",
            0,
        ),
        (
            "fn act() { let copy = |size| check(size); copy(1).is_ok(); }",
            0,
        ),
        (
            "fn act() { let ask = |copy: Copier| { copy(1).is_ok(); }; }",
            0,
        ),
        (
            "fn act(jobs: &[Copier]) { for copy in jobs { copy(1).is_ok(); } }",
            0,
        ),
        (
            "fn act() { { let copy = 1; } copy(from, target).is_ok(); }",
            1,
        ),
        (
            "fn other(copy: u8) {} fn act() { copy(from, target).is_ok(); }",
            1,
        ),
    ] {
        let source = format!("use std::fs::copy;\n{function}\n");
        assert_eq!(lost(&source).len(), found, "{source}");
    }
}

#[test]
fn rust_tells_a_file_from_a_lock_around_it() {
    for (kind, found) in [
        ("&RwLock<File>", 0),
        ("&mut Encoder<File>", 0),
        ("&mut std::fs::File", 1),
        ("&mut BufWriter<File>", 1),
        ("Option<File>", 1),
    ] {
        let source = format!(
            "fn act(log: {kind}) {{\nif let Ok(mut file) = log.write() {{ note(file); }}\n}}\n"
        );
        assert_eq!(lost(&source).len(), found, "{kind}");
    }
}

#[test]
fn rust_flags_an_error_lost_in_a_captured_or_referenced_pattern() {
    for statement in [
        "match fs::read(path) { Ok(text) => Ok(Some(text)), _all @ Err(_) => Ok(None) }",
        "match fs::read(path) { Ok(text) => Ok(Some(text)), Err(_all @ _) => Ok(None) }",
        "match &fs::read(path) { &Ok(ref text) => Ok(Some(text.len())), &Err(_) => Ok(None) }",
        "match fs::write(path, text) { Ok(()) => {} _all @ Err(_) => {} }",
        "let saved = fs::write(path, text); if let &Err(_) = &saved { note(); }",
        "if let done @ Ok(()) = fs::write(path, text) { note(done); }",
    ] {
        assert_eq!(lost(&body(statement)).len(), 1, "{statement}");
    }
}

#[test]
fn rust_keeps_an_error_read_through_a_captured_or_referenced_pattern() {
    for statement in [
        "match fs::write(path, text) { Ok(()) => Ok(()), all @ Err(_) => all }",
        "match fs::read(path) { Ok(text) => Ok(text), Err(all @ _) => Err(all) }",
        "match fs::read(path) { Err(_all @ NOT_FOUND) => Ok(None), other => other.map(Some) }",
        "if let &Err(ref error) = &fs::write(path, text) { warn!(\"{error}\"); }",
    ] {
        assert_eq!(lost(&body(statement)), [], "{statement}");
    }
}
