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

// INVARIANT: I032
#[test]
fn a_file_is_synced_between_its_write_and_its_rename() {
    let findings = linted(UNSYNCED);
    let lines: Vec<_> = findings.iter().map(|item| item["line"].as_u64()).collect();
    assert_eq!(lines, [Some(3)], "{findings:?}");
    let unsynced = SYNCED.replace("    file.sync_all()?;\n", "");
    assert_eq!(linted(&unsynced).len(), 1);
    let justified = UNSYNCED.replace(RENAME, &[EXCEPTION, RENAME].concat());
    for clean in [SYNCED, FOREIGN, justified.as_str()] {
        assert_eq!(linted(clean), Vec::<Value>::new(), "{clean}");
    }
}
