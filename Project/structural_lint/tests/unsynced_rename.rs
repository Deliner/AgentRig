use super::consumer::{LANGUAGES, LEVEL, configured, consumer, lint};
use crate::tests::write;
use serde_json::Value;

const UNSYNCED: &str = "fn save(path: &Path, draft: &Path, text: &str) -> io::Result<()> {
    std::fs::write(draft, text)?;
    std::fs::rename(draft, path)
}
";
const SYNCED: &str = "fn save(path: &Path, draft: &Path, text: &str) -> io::Result<()> {
    let mut file = File::create(draft)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    std::fs::rename(draft, path)
}
";
const FOREIGN: &str = "fn publish(path: &Path, draft: &Path) -> io::Result<()> {
    std::fs::rename(draft, path)
}
";
const ELSEWHERE: &str = "fn publish(path: &Path, draft: &Path, log: &Path) -> io::Result<()> {
    std::fs::write(log, \"published\")?;
    std::fs::rename(draft, path)
}
";
const SYNC: &str = "    file.sync_all()?;\n";
const FILL: &str = "    file.write_all(text.as_bytes())?;\n";
const EXCEPTION: &str = "    // DECISION: D001 source\n";
const RENAME: &str = "    std::fs::rename";

fn linted(source: &str) -> Vec<Value> {
    let config = configured("unsynced-rename", LEVEL).replace(LANGUAGES, r#"extensions: [".rs"]"#);
    let (_temp, root) = consumer(&config);
    write(&root, "src/store.rs", source);
    let (code, findings) = lint(&root);
    let clean = findings.is_empty();
    assert_eq!(code, Some(i32::from(!clean)), "{findings:?}");
    findings
}

// INVARIANT: I034
#[test]
fn a_file_is_synced_between_its_write_and_its_rename() {
    let unsynced = SYNCED.replace(SYNC, "");
    let early = SYNCED.replace(&[FILL, SYNC].concat(), &[SYNC, FILL].concat());
    let late = unsynced.replace("(draft, path)\n", "(draft, path)?;\n    file.sync_all()\n");
    let foreign = SYNCED.replace(SYNC, "    File::open(path)?.sync_all()?;\n");
    let distant = [EXCEPTION, "    std::fs::write"].concat();
    let distant = UNSYNCED.replace("    std::fs::write", &distant);
    let misnamed = EXCEPTION.replace("source", "panic-path");
    let misnamed = UNSYNCED.replace(RENAME, &[&misnamed, RENAME].concat());
    let once = UNSYNCED.to_owned();
    for (source, line) in [
        (&once, 3),
        (&unsynced, 4),
        (&early, 5),
        (&late, 4),
        (&foreign, 5),
        (&distant, 4),
        (&misnamed, 4),
    ] {
        let findings = linted(source);
        let lines: Vec<_> = findings.iter().map(|item| item["line"].as_u64()).collect();
        assert_eq!(lines, [Some(line)], "{source}: {findings:?}");
    }
    let justified = UNSYNCED.replace(RENAME, &[EXCEPTION, RENAME].concat());
    for clean in [SYNCED, FOREIGN, ELSEWHERE, justified.as_str()] {
        assert_eq!(linted(clean), Vec::<Value>::new(), "{clean}");
    }
}
