use crate::structural_lint::languages::{analyze, tests::DETACHED};
use crate::structural_lint::rule_identities::{Kind, Reference};
use std::path::Path;

pub(super) fn lost(source: &str) -> Vec<(usize, Reference)> {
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

pub(super) fn body(statement: &str) -> String {
    format!(
        "use std::fs::remove_file;\nfn act(path: &Path, given: &mut File) -> Answer {{\n{statement}\n}}\n"
    )
}

#[test]
fn rust_flags_file_changes_whose_error_nobody_reads() {
    for statement in [
        "fs::write(path, text);",
        "fs::write(path, text).ok();",
        "match fs::write(path, text) { Err(error) if ready => return Err(error), _ => {} }",
        "drop(fs::write(path, text));",
        "fs::rename(path, target).or_else(|_| fs::copy(path, target).map(note)).ok();",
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
        "if let Err(_) = fs::remove_file(path) { note()?; }",
        "let done = fs::remove_file(path); if let Ok(done) = done { note(done); }",
        "let done = fs::remove_file(path); let done = 1; note(done);",
        "let done = fs::remove_file(path); note(|done| done);",
        "let _ = fs::write(path, text).err();",
        "let failed = fs::write(path, text).err().is_some();",
        "let failure = fs::write(path, text).err(); note(failure.is_none());",
        "match fs::remove_file(path) { Err(error) if error.missing() => {} _ => {} }",
        "match fs::remove_file(path) { Err(error) if error.denied() && !lenient => return Err(error), _ => {} }",
        "let saved = fs::write(path, text); if let Err(_) = &saved { note(); }",
        "if fs::write(path, text).is_err() { return Err(Failure::Unsaved); }",
        "if let Err(ref _error) = fs::write(path, text) { note(); }",
    ] {
        let expected = [(3, Reference::DiscardedResult)];
        assert_eq!(lost(&body(statement)), expected, "{statement}");
    }
}

#[test]
fn rust_flags_a_lost_write_through_a_file_the_function_holds() {
    for statement in [
        "let mut file = File::create(path)?; file.write_all(text).ok();",
        "let _ = given.sync_all();",
        "let _ = File::sync_all(given);",
        "let Ok(mut file) = File::create(path) else { return Err(Failure::Unsaved); }; let _ = file.write_all(text);",
        "if let Ok(mut file) = File::create(path) { let _ = file.write_all(text); } else { return Err(Failure::Unsaved); }",
        "match File::create(path) { Ok(mut file) => { let _ = file.write_all(text); } Err(error) => return Err(error) }",
        "let mut file = File::create(path)?; let saved = file.write(text).is_ok();",
        "let mut file = BufWriter::new(File::create(path)?); let _ = file.flush();",
        "let mut file = { let place = path.join(name); File::create(place)? }; let _ = file.write_all(text);",
        "let mut file = match File::create(path) { Ok(file) => file, Err(error) => return Err(error) }; let _ = file.write_all(text);",
        "let mut file = if new { File::create(path)? } else { connect()? }; let _ = file.write_all(text);",
        "let mut out = File::create(path).map(BufWriter::new)?; let _ = out.flush();",
        "let out = BufWriter::new(File::create(path)?); let _ = out.into_inner()?.sync_all();",
        "let _ = given.by_ref().write_all(text);",
        "let file = File::create(path); if let Ok(mut file) = file { let _ = file.write_all(text); } else { return Err(Failure::Unsaved); }",
        "if let Some(file) = place && let Ok(mut file) = File::create(file) { let _ = file.write_all(text); } else { return Err(Failure::Unsaved); }",
    ] {
        let expected = [(3, Reference::DiscardedResult)];
        assert_eq!(lost(&body(statement)), expected, "{statement}");
    }
}

#[test]
fn rust_leaves_a_socket_alone_that_a_condition_names_again() {
    for statement in [
        "if let Some(mut out) = out { let _ = out.write_all(text); }",
        "if let Some(out) = &mut out { let _ = out.flush(); }",
        "while let Some(mut out) = out { let _ = out.write_all(text); }",
        "if let Ok(out) = File::create(path) && let Some(mut out) = peer(&out) { let _ = out.write_all(text); } else { return Err(Failure::Unsaved); }",
    ] {
        assert_eq!(lost(&body(statement)), [], "{statement}");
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
        "let _ = fs::write(path, text).map_err(|error| eprintln!(\"{error}\"));",
        "let Ok(()) = fs::write(path, text) else { std::process::exit(2) };",
        "let done = fs::remove_file(path); let done = done?;",
        "let done = fs::remove_file(path); for done in done { note(done)?; } done?;",
        "if let Err(error) = fs::remove_file(path) && !error.missing() { return Err(Failure::Kept); }",
        "match fs::remove_file(path) { Err(error) if !error.missing() => return Err(error), _ => {} }",
        "match fs::remove_file(path) { Err(error) if cause(&error) != Missing => warn(error), _ => {} }",
        "if let Some(error) = fs::write(path, text).err() { report(error); }",
        "let Some(error) = fs::write(path, text).err() else { return; }; report(error);",
        "let failure = fs::write(path, text).err(); note(failure.map(report));",
        "match fs::write(path, text) { Err(error) => return Err(error), _ => {} }",
        "match fs::remove_file(path) { Err(error) if error.missing() => {} Err(error) => return Err(error), _ => {} }",
        "match fs::write(path, text) { Err(_) => return Err(Failure::Unsaved), _ => {} }",
        "let mut file = File::create(path)?; for mut file in sockets { let _ = file.write_all(text); } file.sync_all()?;",
        "let mut file = File::create(path)?; each(|mut file| { let _ = file.write_all(text); }); file.sync_all()?;",
        "store.write(path).ok();",
        "remove_directory(path);",
    ] {
        let found = lost(&body(statement));
        let own = found.is_empty() || statement.starts_with("store");
        assert!(own, "{statement}: {found:?}");
    }
}

#[test]
fn rust_keeps_a_failed_file_call_after_which_every_way_fails() {
    for (rest, found) in [
        ("return Err(Failure::Kept);", 0),
        ("note(path); return Err(Failure::Kept);", 0),
        (
            "let failure = Failure::of(path); if strict { note(path)?; } return Err(failure);",
            0,
        ),
        ("each(|item| { return item; }); bail!(\"kept\");", 0),
        (
            "if lenient { return Ok(()); } return Err(Failure::Kept);",
            1,
        ),
        ("note(path); return Ok(());", 1),
        ("note(path);", 1),
    ] {
        for call in ["fs::remove_file(path)", "fs::read(path)"] {
            let statement = format!("if let Ok(done) = {call} {{ return Ok(done); }} {rest}");
            assert_eq!(lost(&body(&statement)).len(), found, "{statement}");
        }
    }
}

#[test]
fn rust_keeps_an_error_that_a_closure_stores() {
    for statement in [
        "let _ = fs::write(path, text).map_err(|error| failures.push(error));",
        "let _ = fs::write(path, text).map_err(|error| { last = Some(error); });",
        "fs::read(path).map_err(|error| failures.push(error)).ok()",
        "match fs::read(path) { Ok(text) => Some(text), Err(error) => { if let Err(lost) = failures.send(error) { eprintln!(\"{lost}\"); } None } }",
        "match fs::read(path) { Ok(text) => Some(text), Err(error) => { match last.replace(error) { None => {} _ => eprintln!(\"again\"), } None } }",
    ] {
        assert_eq!(lost(&body(statement)), [], "{statement}");
    }
    let converted = "let _ = fs::write(path, text).map_err(|error| Failure::Write(error));";
    assert_eq!(lost(&body(converted)).len(), 1);
}

#[test]
fn rust_judges_an_arm_that_names_the_whole_result_by_its_uses() {
    for statement in [
        "match fs::read(path) { Err(error) if error.missing() => Ok(None), other => Ok(Some(other?)) }",
        "match fs::read(path) { Err(error) if !error.missing() => Err(error), other => Ok(other.ok()) }",
    ] {
        assert_eq!(lost(&body(statement)), [], "{statement}");
    }
    for statement in [
        "match fs::write(path, text) { done => done.is_ok() }",
        "match fs::read(path) { Ok(text) if text.is_empty() => None, other => other.ok() }",
    ] {
        assert_eq!(lost(&body(statement)).len(), 1, "{statement}");
    }
}

#[test]
fn rust_takes_a_failed_exit_code_for_a_failure() {
    for statement in [
        "let Ok(text) = fs::read(path) else { return ExitCode::FAILURE; };",
        "if let Ok(text) = fs::read(path) { return note(text); } ExitCode::FAILURE",
    ] {
        assert_eq!(lost(&body(statement)), [], "{statement}");
    }
}

#[test]
fn rust_flags_an_error_that_a_condition_lets_pass() {
    for (statement, kind) in [
        (
            "match fs::read(path) { Ok(text) if !text.is_empty() => Ok(Some(text)), _ => Ok(None) }",
            Reference::SilentError,
        ),
        (
            "match fs::read(path) { Ok(text) if text != old => Ok(Some(text)), Err(_) => Ok(None) }",
            Reference::SilentError,
        ),
        (
            "match fs::copy(path, target) { Ok(size) if size != 0 => note(size), _ => {} }",
            Reference::DiscardedResult,
        ),
        (
            "if let Err(error) = fs::remove_file(path) && error.missing() { note(); }",
            Reference::DiscardedResult,
        ),
        (
            "if let Err(error) = fs::remove_file(path) && cause(&error) == Missing { note(); }",
            Reference::DiscardedResult,
        ),
        (
            "if let Err(error) = fs::remove_file(path) && !error.missing() && strict { return Err(error); }",
            Reference::DiscardedResult,
        ),
        (
            "if let Err(error) = fs::remove_file(path) && strict { return Err(error); }",
            Reference::DiscardedResult,
        ),
    ] {
        assert_eq!(lost(&body(statement)), [(3, kind)], "{statement}");
    }
}

#[test]
fn rust_flags_an_error_told_from_absence_and_lost_all_the_same() {
    for statement in [
        "if let Err(error) = fs::remove_file(path) && cause(&error) != Missing { return false; } true",
        "if let Err(error) = fs::remove_file(path) && !error.missing() {}",
        "match fs::write(path, text).err() { Some(_) => false, None => true }",
        "match fs::write(path, text).err() { None => true, _ => false }",
        "let failure = fs::write(path, text).err(); if let Some(_) = failure { return false; } true",
        "if let None = fs::write(path, text).err() { note(); }",
        "fs::write(path, text).map_or(false, |()| true)",
        "let Err(_) = fs::write(path, text) else { return true; }; false",
        "let Err(error) = fs::write(path, text) else { return true; }; false",
        "let Some(_) = fs::write(path, text).err() else { return true; }; false",
        "let None = fs::write(path, text).err() else { return false; }; true",
        "while let Err(_) = fs::write(path, text) { wait(); }",
        "while let Err(error) = fs::rename(path, target) { wait(); }",
        "fs::remove_file(path).iter().count() == 1",
        "let Some(error) = fs::write(path, text).err() else { return; };",
        "fs::remove_file(path).unwrap_or_else(drop);",
        "fs::remove_file(path).unwrap_or_else(std::mem::drop);",
        "fs::write(path, text).and(store()).is_ok()",
    ] {
        let expected = [(3, Reference::DiscardedResult)];
        assert_eq!(lost(&body(statement)), expected, "{statement}");
    }
    for statement in [
        "if let Err(error) = fs::read(path) && !error.missing() { return Ok(None); } Ok(Some(start))",
        "if let Err(error) = fs::read(path) && !error.missing() { warn!(\"{error}\"); return None; } Some(start)",
        "match fs::read(path).err() { Some(_) => None, None => Some(start) }",
        "fs::read(path).ok().map_or(0, |text| text.len())",
        "fs::read(path).ok().unwrap_or(start)",
        "fs::read(path).into_iter().next()",
        "for text in fs::read(path) { note(text); }",
        "paths.iter().flat_map(|path| fs::read(path)).collect()",
        "let None = fs::read(path).ok() else { return Some(start); }; None",
        "let Err(error) = fs::read(path) else { return Some(start); }; warn!(\"{error}\"); None",
    ] {
        let expected = [(3, Reference::SilentError)];
        assert_eq!(lost(&body(statement)), expected, "{statement}");
    }
}

#[test]
fn rust_flags_a_checked_name_whose_failure_ends_the_function() {
    for statement in [
        "let text = fs::read(path); if text.is_err() { return Ok(None); } text.map(Some)",
        "let text = fs::read(path); if !text.is_ok() { return Ok(None); } text.map(Some)",
        "let text = fs::read(path); if text.is_err() { return Ok(None) } text.map(Some)",
        "let kept = || { let text = fs::read(path); if text.is_err() { return Ok(None); } text.map(Some) }; kept()",
    ] {
        assert_eq!(
            lost(&body(statement)),
            [(3, Reference::SilentError)],
            "{statement}"
        );
    }
    for statement in [
        "let text = fs::read(path); if text.is_err() { return text.map(Some); } note(text)",
        "let text = fs::read(path); if text.is_err() { note(); } text.map(Some)",
        "let text = fs::read(path); if text.is_err() { return Err(Failure::Absent); } text.map(Some)",
        "let text = fs::read(path); if let Err(error) = &text && !error.missing() { return text.map(Some); } if text.is_err() { return Ok(None); } text.map(Some)",
        "let failure = fs::write(path, text).err(); if failure.is_none() { return true; } report(failure)",
        "let saved = fs::write(path, text); let kept = names.filter(|name| { if saved.is_err() { return false; } name.used() }); note(kept); saved",
        "let text = fs::read(path); let task = async { if text.is_err() { return false; } true }; note(task); text",
    ] {
        assert_eq!(lost(&body(statement)), [], "{statement}");
    }
}

#[test]
fn rust_keeps_an_error_that_another_way_passes_on() {
    for statement in [
        "if let Err(error) = fs::remove_file(path) && cause(&error) != Missing { return Err(error); }",
        "if let Err(error) = fs::read(path) && error.missing() { return Ok(None); } Err(Failure::Broken)",
        "if !fs::read(path).is_ok() { return Err(Failure::Absent); }",
        "fs::read(path).map_or(Err(Failure::Absent), |text| Ok(text.len()))",
        "fs::write(path, text).map_or(Err(Failure::Unsaved), |()| Ok(1))",
        "fs::read(path).map(parse).unwrap_or(Err(Failure::Absent))",
        "while let Err(error) = fs::rename(path, target) { if left == 0 { return Err(error); } left -= 1; } Ok(())",
        "while let Some(error) = fs::rename(path, target).err() { report(error); }",
        "while let Err(error) = fs::read(path) && !error.missing() { return Err(error); } Ok(())",
        "for error in fs::write(path, text).err() { report(error); }",
        "paths.iter().map(|path| fs::read(path)).collect()",
        "fs::write(path, text).map(note).unwrap_or(Err(Failure::Unsaved))",
        "fs::read(path).ok().map(parse).unwrap_or(Err(Failure::Absent))",
        "let None = fs::write(path, text).err() else { return Err(Failure::Unsaved); }; Ok(true)",
        "let None = fs::read(path).err() else { bail!(\"unreadable\") }; Ok(true)",
        "let Err(_) = fs::write(path, text) else { return Ok(true); }; Err(Failure::Unsaved)",
        "let Err(error) = fs::write(path, text) else { return Ok(()); }; Err(error)",
        "fs::read(path).ok().map_or(Err(Failure::Absent), |text| Ok(text.len()))",
        "fs::read(path).ok().map_or_else(|| Err(Failure::Absent), |text| Ok(text.len()))",
        "fs::read(path).as_ref().ok().cloned().ok_or(Failure::Absent)",
        "fs::read(path).ok().zip(limit).ok_or_else(|| Failure::Absent)",
        "match fs::read(path) { Ok(text) => Ok(text), Err(_) => Err::<Vec<u8>, Failure>(Failure::Absent) }",
        "fs::write(path, text).or_else(|_| Err::<(), Failure>(Failure::Unsaved))",
        "fs::write(path, text).ok().map_or_else(|| Err(Failure::Unsaved), |()| Ok(1))",
        "match fs::write(path, text).err() { Some(error) => report(error), _ => {} }",
        "fs::rename(path, target).or_else(|_| fs::copy(path, target).map(note))?;",
        "let child = Command::new(name).stdout(File::create(path)?).spawn()?; let _ = child.write_all(text);",
        "let done = fs::remove_file(path); if let Err(error) = &done && error.missing() { return Ok(()); } done",
    ] {
        assert_eq!(lost(&body(statement)), [], "{statement}");
    }
}

#[test]
fn rust_tells_a_name_of_the_function_from_the_same_name_elsewhere() {
    for statement in [
        "let saved = fs::write(path, text); match attempt { last if last == LIMIT || saved.is_ok() => return saved, _ => {} }",
        "for given in sockets { let _ = given.write_all(text); }",
        "let mut given = TcpStream::connect(path)?; let _ = given.write_all(text);",
        "let mut out = BufWriter::new(socket); let _ = out.write_all(text);",
        "for (name, mut given) in sockets { let _ = given.write_all(name); }",
        "let (log, mut socket) = (File::create(path)?, connect()?); let _ = socket.write_all(text);",
        "let journal = Journal { file: File::create(path)?, lines: 0 }; let _ = journal.write(text);",
        "let mut socket = { let config = File::open(path)?; dial(&config)? }; let _ = socket.write_all(text);",
        "let mut socket = match File::open(path) { Ok(config) => dial(&config)?, Err(error) => return Err(error) }; let _ = socket.write_all(text);",
        "let mut out = File::open(path).and_then(|config| dial(&config))?; let _ = out.flush();",
    ] {
        assert_eq!(lost(&body(statement)), [], "{statement}");
    }
    for statement in [
        "if let Err(error) = fs::remove_file(path) { log::error!(\"cannot remove\"); }",
        "if let Err(error) = fs::remove_file(path) { error!(\"cannot remove\"); }",
        "if let Err(error) = fs::remove_file(path) { note(state.error); }",
        "let file = File::create(path)?; let mut out = BufWriter::new(file); let done = out.write_all(text).is_ok();",
        "let mut out = LineWriter::with_capacity(64, &mut given); let _ = out.flush();",
        "let mut out = given; let _ = out.write_all(text);",
    ] {
        let expected = [(3, Reference::DiscardedResult)];
        assert_eq!(lost(&body(statement)), expected, "{statement}");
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
        "let Ok(text) = fs::read(path) else { fs::write(path, start)?; return Ok(None); };",
        "match fs::read(path) { Ok(text) => Ok(Some(text)), Err(_) => { store()?; Ok(None) } }",
        "let text = fs::read(path); match text { Ok(text) => Some(text), Err(_) => None }",
        "paths.filter_map(|path| fs::read(path).ok())",
        "fs::read(path).or(Ok(start))",
        "match fs::read(path) { Err(error) if error.broken() => Err(error), Err(_) => Ok(None) }",
        "if let Ok(text) = fs::read(path) { return text; } ensure!(ready);",
        "match fs::read(path) { Err(error) if error.denied() && !lenient => Err(error), Err(_) => Ok(None) }",
        "match fs::read(path) { Err(error) if !error.missing() && strict => Err(error), Err(_) => Ok(None) }",
        "match fs::read(path) { Err(error) if !(error.missing() || lenient) => Err(error), Err(_) => Ok(None) }",
        "let text = fs::read(path); match &text { Ok(text) => Some(text.clone()), Err(_) => None }",
        "let text = fs::read(path); Ok(text.as_ref().ok().cloned())",
        "let Ok(mut file) = File::open(path) else { return Err(Failure::Absent); }; if file.read_to_end(&mut text).is_err() { return Ok(None); }",
        "if fs::read(path).is_ok() { note(); }",
        "fs::read(path).inspect_err(|error| eprintln!(\"{error}\")).unwrap_or_default()",
        "let known = fs::read(path).is_err();",
        "let text = fs::read(path).or_else(|_| fs::read_to_string(target))?;",
        "let text = fs::read(path).or(fs::read(target))?;",
        "if !fs::read(path).is_err() { note(); }",
        "let text = fs::read(path).ok(); if text.is_none() { return Ok(None); }",
    ] {
        let found = lost(&body(statement));
        let kinds: Vec<_> = found.iter().map(|(line, _)| *line).collect();
        assert_eq!(kinds, [3], "{statement}: {found:?}");
    }
}

#[test]
fn rust_flags_a_read_error_only_logged_before_the_answer_none() {
    for statement in [
        "match fs::read(path) { Ok(text) => Some(text), Err(error) => { warn!(\"{error}\"); None } }",
        "if let Err(error) = fs::read(path) { eprintln!(\"{error}\"); return Ok(None); }",
        "fs::read(path).unwrap_or_else(|error| { log::error!(\"{error}\"); None })",
        "fs::read(path).map_err(|error| eprintln!(\"{error}\")).ok()",
        "fs::read(path).inspect_err(|error| eprintln!(\"{error}\")).ok()",
        "match fs::read(path) { Ok(text) => Ok(Some(text)), Err(error) => { if !error.missing() { warn!(\"{error}\"); } Ok(None) } }",
        "fs::read(path).or_else(|error| { if error.missing() { debug!(); } else { warn!(\"{error}\"); } Ok(None) })",
        "match fs::read(path) { Ok(text) => Some(text), Err(error) => { match cause(&error) { NotFound => {} _ => warn!(\"{error}\"), } None } }",
        "match fs::read(path) { Ok(text) => Some(text), Err(error) => { if error.missing() { return None; } warn!(\"{error}\"); None } }",
        "match fs::read(path) { Ok(text) => Some(text), Err(error) => match cause(&error) { NotFound => None, _ => { warn!(\"{error}\"); None } } }",
        "match fs::read(path) { Ok(text) => Some(text), Err(error) => if error.missing() { None } else { warn!(\"{error}\"); None } }",
        "match fs::read(path) { Ok(text) => Some(text), Err(mut error) => None }",
    ] {
        let expected = [(3, Reference::SilentError)];
        assert_eq!(lost(&body(statement)), expected, "{statement}");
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
        "let Ok(bytes) = fs::read(path) else { eprintln!(\"unreadable\"); std::process::exit(2); };",
        "let Ok(bytes) = fs::read(path) else { Err(Failure::Absent)? };",
        "fs::read(path).or(Err(Failure::Absent))",
        "if let Ok(text) = fs::read(path) { return Ok(text); } Err(Failure::Absent)",
        "if let Ok(text) = fs::read(path) { return Ok(text); } bail!(\"unreadable\");",
        "match fs::read(path) { Ok(text) => Ok(Some(text)), Err(error) if !error.missing() => Err(error), Err(_) => Ok(None) }",
        "match fs::read(path).map_err(kind) { Ok(text) => Ok(Some(text)), Err(NotFound) => Ok(None), Err(kind) => Err(kind) }",
        "match fs::read(path) { Err(error) if error.missing() => { note(); Ok(None) } other => other.map(Some) }",
        "match fs::read(path) { Ok(bytes) => Ok(bytes), Err(error) => { warn!(\"{error}\"); Err(error) } }",
        "match fs::read(path) { Err(error) if !error.missing() && !error.denied() => Err(error), Err(_) => Ok(None) }",
        "match fs::read(path) { Ok(text) => Ok(Some(text)), Err(error) => { if !error.missing() { return Err(error); } Ok(None) } }",
        "let text = fs::read(path); if let Err(error) = &text && error.missing() { return Ok(None); } text.map(Some)",
        "if fs::read(path).is_err() { return Err(Failure::Absent); }",
        "let text = fs::read(path).ok(); if text.is_none() { return Err(Failure::Absent); }",
        "match fs::read(path) { Err(error) => Err(error), _ => Ok(None) }",
        "match fs::read(path) { Ok(text) => Ok(Some(text)), Err(error) => match cause(&error) { NotFound => Ok(None), _ => Err(error) } }",
        "match fs::read(path) { Ok(text) => Some(text), Err(error) => { match cause(&error) { NotFound => {} _ => failures.push(error), } None } }",
        "if fs::read(path).is_ok() { return Ok(()); } Err(Failure::Absent)",
        "if ready { note(); } else if let Ok(text) = fs::read(path) { return Ok(text); } Err(Failure::Absent)",
    ] {
        assert_eq!(lost(&body(statement)), [], "{statement}");
    }
    let test = format!(
        "#[cfg(test)]\nmod tests {{\n{}}}\n",
        body("fs::read(path).ok()")
    );
    assert_eq!(lost(&test), []);
    let lazy = "static TEXT: LazyLock<String> = LazyLock::new(|| {\nlet text = fs::read_to_string(path);\ntext.expect(\"readable\")\n});\n";
    assert_eq!(lost(lazy), []);
}

#[test]
fn rust_reports_a_read_answered_with_a_verdict_once() {
    let source = "fn ready(path: &Path) -> io::Result<bool> {\nmatch fs::read(path) {\nOk(_) => Ok(true),\nErr(_) => Ok(false),\n}\n}\n";
    assert_eq!(lost(source), [(4, Reference::SilentError)]);
}

#[test]
fn rust_reports_a_read_beside_a_verdict_about_another_call() {
    let source = "fn ready(path: &Path) -> io::Result<bool> {\nmatch probe() {\nOk(()) => Ok(fs::read(path).is_ok()),\nErr(_) => Ok(false),\n}\n}\n";
    let expected = [3, 4].map(|line| (line, Reference::SilentError));
    assert_eq!(lost(source), expected);
    for judged in [
        "parse(&fs::read(path).unwrap_or_default())",
        "fs::read_to_string(path).unwrap_or_default().parse::<u32>()",
    ] {
        let source = format!(
            "fn ready(path: &Path) -> io::Result<bool> {{\nmatch {judged} {{\nOk(_) => Ok(true),\nErr(_) => Ok(false),\n}}\n}}\n"
        );
        let expected = [2, 4].map(|line| (line, Reference::SilentError));
        assert_eq!(lost(&source), expected, "{judged}");
    }
}

#[test]
fn rust_follows_a_name_bound_again_and_again() {
    let chain = "let text = step(text);\n".repeat(200);
    let statement = format!("let text = fs::read(path).ok();\n{chain}");
    assert_eq!(lost(&body(&statement)), [(3, Reference::SilentError)]);
}
