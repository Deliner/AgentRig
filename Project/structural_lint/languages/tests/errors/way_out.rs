use super::file_outcome::{body, lost};

fn lost_before(rest: &str) -> [usize; 2] {
    ["fs::remove_file(path)", "fs::read(path)"].map(|call| {
        let statement = format!("if let Ok(done) = {call} {{ return Ok(done); }} {rest}");
        lost(&body(&statement)).len()
    })
}

#[test]
fn rust_keeps_a_failed_file_call_after_which_every_way_fails() {
    for rest in [
        "return Err(Failure::Kept);",
        "note(path); return Err(Failure::Kept);",
        "let failure = Failure::of(path); if strict { note(path)?; } return Err(failure);",
        "each(|item| { return item; }); bail!(\"kept\");",
        "if strict { return Err(Failure::Strict); } return Err(Failure::Kept);",
        "if strict { Err(Failure::Strict) } else { bail!(\"kept\") }",
        "match strict { true => Err(Failure::Strict), false => return Err(Failure::Kept) }",
        "let Some(name) = name else { return Err(Failure::Named); }; Err(Failure::Kept)",
        "for name in names { if name.empty() { continue; } note(name); } Err(Failure::Kept)",
        "'all: for name in names { for part in name { continue 'all; } } Err(Failure::Kept)",
        "note(async { if strict { return 1; } 2 }); Err(Failure::Kept)",
        "loop { note(path); return Err(Failure::Kept); }",
        "loop { if strict { continue; } return Err(Failure::Kept); }",
        "'log: { if strict { break 'log; } note(path); } Err(Failure::Kept)",
        "Err(Failure::Kept).context(\"load\")",
        "Err(Failure::Kept).map_err(Failure::from)?",
        "Some(Err(Failure::Kept))",
    ] {
        assert_eq!(lost_before(rest), [0, 0], "{rest}");
    }
}

#[test]
fn rust_flags_a_failed_file_call_after_which_some_way_answers() {
    for rest in [
        "if lenient { return Ok(()); } return Err(Failure::Kept);",
        "note(path); return Ok(());",
        "for name in names { if name.empty() { return Ok(()); } } Err(Failure::Kept)",
        "match strict { true => Err(Failure::Strict), false => Ok(()) }",
        "if strict { return Err(Failure::Strict); }",
        "'all: loop { for name in names { break 'all; } } Ok(())",
        "ensure!(strict); Ok(())",
        "loop { if strict { break; } return Err(Failure::Kept); } Ok(())",
        "'log: { if strict { break 'log; } return Err(Failure::Kept); } Ok(())",
        "text.parse().or(Err(Failure::Kept))",
        "std::process::exit(0);",
        "note(path);",
    ] {
        assert_eq!(lost_before(rest), [1, 1], "{rest}");
    }
}

#[test]
fn rust_flags_a_failed_file_call_that_leaves_before_a_later_failure() {
    for (way, found) in [
        ("return Ok(());", 1),
        ("break;", 1),
        ("continue;", 1),
        ("if lenient { return Ok(()); }", 1),
        ("note(path);", 0),
        ("return Err(Failure::Absent);", 0),
    ] {
        for choice in [
            format!("if let Ok(done) = fs::read(path) {{ note(done); }} else {{ {way} }}"),
            format!("if strict {{}} else if let Ok(done) = fs::read(path) {{}} else {{ {way} }}"),
            format!("if fs::read(path).is_ok() {{ note(path); }} else {{ {way} }}"),
            format!("if fs::read(path).is_err() {{ {way} }}"),
            format!("if let Err(_) = fs::remove_file(path) {{ {way} }}"),
            format!("match fs::remove_file(path) {{ Ok(()) => {{}} Err(_) => {{ {way} }} }}"),
        ] {
            let statement = format!("loop {{ {choice} return Err(Failure::Kept); }}");
            assert_eq!(lost(&body(&statement)).len(), found, "{statement}");
        }
    }
}

#[test]
fn rust_judges_the_branch_of_a_failed_file_call_by_every_way_out_of_it() {
    for (way, found) in [
        (
            "if lenient { return Ok(()); } return Err(Failure::Kept);",
            1,
        ),
        (
            "if strict { return Err(Failure::Strict); } return Ok(());",
            1,
        ),
        ("ensure!(strict); return Ok(());", 1),
        (
            "if let Err(error) = check() { return Err(error); } return Ok(());",
            1,
        ),
        ("std::process::exit(0);", 1),
        (
            "if strict { return Err(Failure::Strict); } return Err(Failure::Kept);",
            0,
        ),
        ("if strict { bail!(\"strict\"); } std::process::exit(2);", 0),
        ("return Err(Failure::Kept).context(\"load\");", 0),
        ("return Some(Err(Failure::Kept));", 0),
    ] {
        for statement in [
            format!("match fs::read(path) {{ Ok(done) => Ok(done), Err(_) => {{ {way} }} }}"),
            format!("let Ok(done) = fs::read(path) else {{ {way} }}; Ok(done)"),
            format!("fs::read(path).unwrap_or_else(|_| {{ {way} }})"),
            format!("if let Err(_) = fs::write(path, text) {{ {way} }} Ok(())"),
            format!("let Err(_) = fs::remove_file(path) else {{ return Ok(()); }}; {way}"),
            format!("fs::write(path, text).or_else(|_| {{ {way} }})"),
        ] {
            assert_eq!(lost(&body(&statement)).len(), found, "{statement}");
        }
    }
}

#[test]
fn rust_follows_a_failed_file_call_out_of_the_blocks_around_it() {
    let call = "if let Ok(done) = fs::read(path) { return Ok(done); }";
    let refused = "let Ok(done) = fs::read(path) else { break 'load; }; return Ok(done);";
    for around in [
        format!("'load: {{ {refused} }}"),
        format!("if strict {{ {call} }}"),
        format!("match strict {{ true => {{ {call} }} false => {{}} }}"),
        format!("unsafe {{ {call} }}"),
    ] {
        for (rest, found) in [("Err(Failure::Kept)", 0), ("Ok(Vec::new())", 1)] {
            let statement = format!("{around} {rest}");
            assert_eq!(lost(&body(&statement)).len(), found, "{statement}");
        }
    }
    let repeated = format!("for path in paths {{ {call} }} Err(Failure::Kept)");
    assert_eq!(lost(&body(&repeated)).len(), 1);
}

#[test]
fn rust_judges_a_failed_file_call_in_a_condition_by_what_the_condition_chooses() {
    let read = "match fs::read(path) { Ok(done) => done.is_empty(), Err(_) => true }";
    for (choice, found) in [
        (format!("if {read} {{ return Ok(()); }}"), 1),
        (format!("if strict && {read} {{ return Ok(()); }}"), 1),
        (
            format!("if !({read}) {{ note(path); }} else {{ return Ok(()); }}"),
            1,
        ),
        (
            format!("match {read} {{ true => return Ok(()), false => {{}} }}"),
            1,
        ),
        (
            format!("match strict {{ true if {read} => return Ok(()), _ => {{}} }}"),
            1,
        ),
        (format!("let true = {read} else {{ return Ok(()); }};"), 1),
        (format!("if strict {{ return note({read}); }}"), 1),
        (format!("if {read} {{ return Err(Failure::Empty); }}"), 0),
        (
            format!("let true = {read} else {{ return Err(Failure::Empty); }};"),
            0,
        ),
    ] {
        let statement = format!("{choice} Err(Failure::Kept)");
        assert_eq!(lost(&body(&statement)).len(), found, "{statement}");
    }
}

#[test]
fn rust_judges_a_failed_file_call_in_a_guard_by_the_arm_it_leads_to() {
    for (guard, own, other, found) in [
        ("Ok(done)", "Ok(done)", "Err(Failure::Kept)", 0),
        ("Ok(done)", "Ok(done)", "Ok(Vec::new())", 1),
        ("Err(_)", "Err(Failure::Kept)", "Ok(Vec::new())", 0),
        ("Err(_)", "Ok(Vec::new())", "Err(Failure::Kept)", 1),
    ] {
        let statement =
            format!("match kind {{ 1 if let {guard} = fs::read(path) => {own}, _ => {other} }}");
        assert_eq!(lost(&body(&statement)).len(), found, "{statement}");
    }
}

#[test]
fn rust_flags_a_checked_name_whose_failure_answers_on_some_way() {
    for (refusal, found) in [
        ("if strict { return Ok(()); } else { return Ok(()); }", 1),
        (
            "match strict { true => return Ok(()), false => return Ok(()) }",
            1,
        ),
        ("if strict { return Ok(()); }", 1),
        (
            "if strict { return Err(Failure::Strict); } return Ok(());",
            1,
        ),
        ("if strict { return Err(Failure::Strict); }", 0),
        ("note(path);", 0),
    ] {
        for call in ["fs::read(path)", "fs::write(path, text)"] {
            let statement = format!("let done = {call}; if done.is_err() {{ {refusal} }} done");
            assert_eq!(lost(&body(&statement)).len(), found, "{statement}");
        }
    }
}
