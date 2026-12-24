// DECISION: D261
use super::clippy_settings::{Revisions as ClippyRevisions, Settings};
use super::sides::Sides;
use super::{checks, marks, rules};
use serde_json::Value;

const PATHS: [&str; 4] = ["lint", "memory", "runtime", "service"];
const UNREADABLE: &str = "settings that cannot be read";

#[derive(Clone, Copy)]
pub enum Marks {
    Free,
    Weaken,
}

#[derive(Clone, Copy)]
pub struct Revised<'a> {
    pub committed: &'a str,
    pub staged: &'a str,
    pub marks: Marks,
}

pub fn weakened_lint(revised: Revised<'_>) -> Vec<String> {
    judged(revised, |whole| {
        let mut weakened = whole.loosened(|key, field| match key {
            "rules" => true,
            "exclude" => field.shrunk(),
            _ => field.unchanged(),
        });
        weakened.extend(rules::weakened(whole.field("rules")));
        weakened
    })
}

pub fn weakened_checks(revised: Revised<'_>) -> Vec<String> {
    judged(revised, checks::weakened)
}

pub fn weakened_project(revised: Revised<'_>) -> Vec<String> {
    judged(revised, |whole| {
        let paths = whole.field("paths");
        let moved = PATHS.iter().filter(|name| !paths.field(name).unchanged());
        let mut weakened: Vec<String> = moved.map(|name| format!("paths.{name}")).collect();
        let lint = whole.field("capabilities").field("lint");
        let enabled = lint.staged == Some(&Value::Bool(true));
        let disabled = !enabled && !lint.unchanged();
        if disabled {
            weakened.push("capabilities.lint".to_owned());
        }
        weakened
    })
}

pub fn weakened_rust(revised: Revised<'_>) -> Vec<String> {
    judged(revised, |whole| {
        let manifest = whole.field("manifest");
        let kept = manifest.committed.is_none() || manifest.unchanged();
        let weakened = (!kept).then(|| "manifest".to_owned());
        weakened.into_iter().collect()
    })
}

pub fn weakened_clippy(revised: Revised<'_>) -> Vec<String> {
    let sides = [revised.committed, revised.staged].map(Settings::read);
    let [Some(committed), Some(staged)] = sides else {
        return vec![UNREADABLE.to_owned()];
    };
    ClippyRevisions { committed, staged }.weakened()
}

fn judged(revised: Revised<'_>, judge: impl FnOnce(Sides<'_>) -> Vec<String>) -> Vec<String> {
    let decode = crate::settings_model::strict_yaml::decode::<Value>;
    let sides = [decode(revised.committed), decode(revised.staged)];
    let [Ok(committed), Ok(staged)] = sides else {
        return vec![UNREADABLE.to_owned()];
    };
    let whole = Sides {
        committed: Some(&committed),
        staged: Some(&staged),
    };
    let mut weakened = judge(whole);
    match revised.marks {
        Marks::Free => {}
        Marks::Weaken => weakened.extend(marks::added(whole)),
    }
    weakened
}
