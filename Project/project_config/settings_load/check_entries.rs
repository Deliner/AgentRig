use crate::settings_model::paths::IncludeEntries;
use crate::settings_model::project_model::Check;

pub fn check_entries(check: &Check) -> impl Iterator<Item = IncludeEntries<'_>> {
    let own = IncludeEntries {
        include: &check.include,
        empty: &check.empty,
    };
    let groups = check.affected.iter().map(|group| IncludeEntries {
        include: &group.include,
        empty: &group.empty,
    });
    std::iter::once(own).chain(groups)
}
