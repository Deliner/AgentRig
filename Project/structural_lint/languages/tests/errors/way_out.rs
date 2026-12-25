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
