use super::content::{Change, Content};
use crate::system_access::vcs::Repository;
use anyhow::Result;

pub(super) fn replay(
    repository: &Repository<'_>,
    onto: &Content,
    change: &Change,
) -> Result<Option<Content>> {
    let direct = *onto == change.before;
    if direct {
        return Ok(Some(change.after.clone()));
    }
    let sides = [onto, &change.before, &change.after].map(Content::file);
    let [Some(onto), Some(before), Some(after)] = sides else {
        return Ok(None);
    };
    let [ours, base, theirs] = [onto, before, after].map(|file| file.object);
    let arguments = ["merge-file", "-q", "--object-id", ours, base, theirs];
    let merged = repository.command(&arguments).output()?;
    let conflicting = !merged.status.success();
    if conflicting {
        return Ok(None);
    }
    let kept = before.kind == after.kind;
    Ok(Some(Content::Stored {
        kind: if kept { onto.kind } else { after.kind },
        object: String::from_utf8(merged.stdout)?.trim().to_owned(),
    }))
}
