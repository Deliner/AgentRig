use super::measured;
use crate::structural_lint::rule_identities::ControlFlow;

fn unsynced(body: &str) -> usize {
    let source = format!("fn save(draft: &Path, path: &Path) -> Result<()> {{\n{body}\n}}\n");
    measured(&source, ControlFlow::UnsyncedRename).len()
}

#[test]
fn rust_flags_a_rename_after_an_unsynced_write_of_the_same_path() {
    for body in [
        "fs::write(&draft, text)?; fs::rename(draft, path)?;",
        "fs::copy(source, draft)?; fs::rename(draft.as_path(), path)?;",
        "let file = File::create(draft)?; fs::rename(draft, path)?;",
        "let mut file = OpenOptions::new().write(true).open(draft)?; file.write_all(text)?; fs::rename(draft, path)?;",
        "let mut file = File::create(draft)?; file.sync_all()?; file.write_all(text)?; fs::rename(draft, path)?;",
        "let other = File::create(log)?; fs::write(draft, text)?; other.sync_all()?; fs::rename(draft, path)?;",
        "let other = File::create(log)?; fs::write(draft, text)?; File::sync_all(&other)?; fs::rename(draft, path)?;",
        "if fresh { fs::write(draft, text)?; } fs::rename(draft, path)?;",
        "let put = || { fs::write(draft, text)?; return Ok(()); }; put()?; fs::rename(draft, path)?;",
        "async { return fs::write(draft, text); }.await?; fs::rename(draft, path)?;",
        "if fresh { fs::write(draft, text)?; ensure!(fresh); } fs::rename(draft, path)?;",
        "if let Err(error) = fs::write(draft, text) { return Err(error); } else { fs::rename(draft, path)?; }",
        "if fs::write(draft, text).is_err() { fail()?; } else { fs::rename(draft, path)?; }",
        "let file = File::create(draft)?; if durable { file.sync_all()?; return Ok(()); } fs::rename(draft, path)?;",
        "let file = File::create(draft)?; match mode { Mode::Save => file.sync_all()?, Mode::Fast => fs::rename(draft, path)?, }",
        "match mode { Mode::Save => { fs::write(draft, text)?; fs::rename(draft, path)?; } Mode::Keep => {} }",
        "loop { let file = File::create(draft)?; if durable { file.sync_all()?; continue; } fs::rename(draft, path)?; }",
        "'drafts: loop { let file = File::create(draft)?; for part in parts { if durable { file.sync_all()?; continue 'drafts; } } fs::rename(draft, path)?; }",
        "loop { let file = File::create(draft)?; if durable { file.sync_all()?; break Ok(None); } fs::rename(draft, path)?; }",
        "'parts: for part in parts { for piece in pieces { fs::write(draft, part)?; continue 'parts; } } fs::rename(draft, path)?;",
        "if fast { fs::write(draft, text)?; } else { let file = File::create(draft)?; file.sync_all()?; } fs::rename(draft, path)?;",
        "match mode { Mode::Fast => { fs::write(draft, text)?; } Mode::Save => { let file = File::create(draft)?; file.sync_all()?; } } fs::rename(draft, path)?;",
        "for part in parts { if last { fs::write(draft, part)?; break; } } fs::rename(draft, path)?;",
        "let file = File::create(draft)?; if let Ok(file) = File::open(log) { file.sync_all()?; } fs::rename(draft, path)?;",
        "for draft in drafts { fs::write(root.join(draft), text)?; fs::rename(root.join(draft), path)?; }",
        "let file = File::create(draft)?; for draft in drafts { File::open(draft)?.sync_all()?; } fs::rename(draft, path)?;",
        "'save: { let file = File::create(draft)?; if durable { file.sync_all()?; break 'save; } fs::rename(draft, path)?; }",
        "if fresh { fs::write(draft, text)?; if strict { return Ok(()); } else { note(); } } fs::rename(draft, path)?;",
        "let file = File::open(draft)?; let mut out = BufWriter::new(File::create(draft)?); out.flush()?; fs::rename(draft, path)?;",
        "let mut file = if fresh { File::create(draft)? } else { OpenOptions::new().append(true).open(log)? }; file.write_all(text)?; if fresh { fs::rename(draft, path)?; }",
    ] {
        assert_eq!(unsynced(body), 1, "{body}");
    }
}

#[test]
fn rust_keeps_a_rename_after_a_sync_or_of_a_file_it_did_not_write() {
    for body in [
        "fs::write(draft, text)?; File::open(draft)?.sync_all()?; fs::rename(draft, path)?;",
        "let file = File::create(draft)?; file.sync_data()?; fs::rename(draft, path)?;",
        "fs::write(draft, text)?; held.sync_all()?; fs::rename(draft, path)?;",
        "let mut file = File::create(draft)?; file.write_all(text)?; File::sync_all(&file)?; fs::rename(draft, path)?;",
        "fs::copy(draft, backup)?; fs::rename(draft, path)?;",
        "fs::rename(draft, path)?; fs::write(draft, text)?;",
        "let file = File::open(draft)?; fs::rename(draft, path)?;",
        "store.rename(draft, path)?;",
        "let mut file = File::create(draft)?; let synced = (|| { file.write_all(text)?; return file.sync_all(); })(); synced?; fs::rename(draft, path)?;",
        "let put = || { if fresh { return fs::write(draft, text); } fs::rename(draft, path) }; put()?;",
        "let file = File::create(draft)?; if let Err(error) = file.sync_all() { return Err(error); } else { fs::rename(draft, path)?; }",
        "fs::write(draft, text)?; File::open(draft.clone())?.sync_all()?; fs::rename(&draft, path)?;",
        "if fresh { fs::write(draft, text)?; } else { fs::rename(draft, path)?; }",
        "if fresh { fs::write(draft, text)?; return Ok(()); } fs::rename(draft, path)?;",
        "if fresh { return fs::write(draft, text); } fs::rename(draft, path)?;",
        "if fresh { fs::write(draft, text)?; std::process::exit(0); } fs::rename(draft, path)?;",
        "match mode { Mode::Save => fs::write(draft, text)?, Mode::Rotate => fs::rename(draft, path)?, }",
        "'drafts: for draft in drafts { for part in parts { fs::write(draft, part)?; continue 'drafts; } fs::rename(draft, path)?; }",
        "loop { if fresh { fs::write(draft, text)?; break Ok(None); } fs::rename(draft, path)?; }",
        "if fast { fs::write(draft, text)?; } else { File::create(draft)?; } File::open(draft)?.sync_all()?; fs::rename(draft, path)?;",
        "File::create(draft)?.sync_all()?; fs::rename(draft, path)?;",
        "for draft in reports { fs::write(draft, text)?; } for draft in logs { fs::rename(draft, path)?; }",
        "for (draft, text) in reports { fs::write(draft, text)?; } for (draft, path) in logs { fs::rename(draft, path)?; }",
        "let draft = root.join(\"a\"); fs::write(&draft, text)?; let draft = root.join(\"b\"); fs::rename(&draft, path)?;",
        "reports.each(|draft| fs::write(draft, text))?; logs.each(|draft| fs::rename(draft, path))?;",
        "fn noted(draft: &Path) -> Result<()> { fs::write(draft, text) } noted(log)?; fs::rename(draft, path)?;",
        "if fresh { fs::write(draft, text)?; if strict { return Err(failure); } else { return Ok(()); } } fs::rename(draft, path)?;",
        "if fresh { fs::write(draft, text)?; match mode { Mode::Save => return Ok(()), Mode::Keep => bail!(mode) } } fs::rename(draft, path)?;",
        "for draft in drafts { if fresh { fs::write(draft, text)?; continue; } fs::rename(draft, path)?; }",
        "let file = File::create(draft)?; if ready { let file = 1; note(file); } file.sync_all()?; fs::rename(draft, path)?;",
        "let mut file = if fresh { File::create(draft)? } else { OpenOptions::new().append(true).open(log)? }; file.write_all(text)?; file.sync_all()?; if fresh { fs::rename(draft, path)?; }",
    ] {
        assert_eq!(unsynced(body), 0, "{body}");
    }
    let test = "#[cfg(test)]\nmod tests {\nfn save() {\nfs::write(draft, text).unwrap();\nfs::rename(draft, path).unwrap();\n}\n}\n";
    assert!(measured(test, ControlFlow::UnsyncedRename).is_empty());
}
