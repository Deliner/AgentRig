use super::input::patches;
use serde_json::Value;

#[derive(Clone, Copy)]
pub struct Edited<'a> {
    pub named: &'a str,
    pub before: &'a str,
}

pub fn rewritten(payload: &Value, file: Edited<'_>) -> Option<String> {
    let before = file.before;
    if let Some(old) = payload["old_string"].as_str() {
        let new = payload["new_string"].as_str()?;
        let all = payload["replace_all"] == true;
        let count = if all { usize::MAX } else { 1 };
        return before
            .contains(old)
            .then(|| before.replacen(old, new, count));
    }
    if let Some(content) = payload["content"].as_str() {
        return Some(content.to_owned());
    }
    patches(payload).find_map(|patch| patched(patch, file))
}

fn patched(patch: &str, file: Edited<'_>) -> Option<String> {
    let Edited { named, before } = file;
    let header = format!("*** Update File: {named}");
    let once = patch.lines().filter(|line| *line == header).count() == 1;
    let mut lines = patch.lines().skip_while(|line| *line != header);
    once.then(|| lines.next()).flatten()?;
    let section: Vec<&str> = lines
        .take_while(|line| !line.starts_with("*** ") || *line == "*** End of File")
        .filter(|line| *line != "*** End of File")
        .collect();
    let mut content: Vec<&str> = before.lines().collect();
    let mut from = 0;
    let hunks = section.split(|line| line.starts_with("@@"));
    let mut applied = false;
    for hunk in hunks.filter(|hunk| !hunk.is_empty()) {
        let old = side(hunk, '-');
        let unanchored = old.is_empty();
        if unanchored {
            return None;
        }
        let new = side(hunk, '+');
        let rest = content.get(from..)?;
        let start = from + rest.windows(old.len()).position(|window| window == old)?;
        from = start + new.len();
        content.splice(start..start + old.len(), new);
        applied = true;
    }
    applied.then(|| content.join("\n") + "\n")
}

fn side<'a>(hunk: &[&'a str], changed: char) -> Vec<&'a str> {
    hunk.iter()
        .filter_map(|line| {
            let blank = line.is_empty();
            let kept = line.strip_prefix([' ', changed]);
            kept.or(blank.then_some(*line))
        })
        .collect()
}
