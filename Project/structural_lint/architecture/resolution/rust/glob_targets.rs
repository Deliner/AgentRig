use super::name_query::{Asker, Kind, Wanted};
use super::resolver::{Followed, Rust};

struct Place {
    module: Vec<String>,
    index: usize,
}

impl Rust<'_> {
    // DECISION: D136
    pub(super) fn follow_globs(&mut self) {
        let mut waiting = self.glob_places();
        let mut progressed = true;
        while progressed {
            let before = waiting.len();
            waiting.retain(|place| !self.settled(place));
            progressed = waiting.len() < before;
        }
        for place in &waiting {
            self.record(place, Followed::Skipped);
        }
        let last: Vec<_> = waiting
            .iter()
            .map(|place| (place, self.follow(place)))
            .collect();
        for (place, followed) in last {
            self.record(place, followed);
        }
    }

    fn glob_places(&self) -> Vec<Place> {
        let mut places = Vec::new();
        for (module, globs) in &self.globs {
            places.extend((0..globs.len()).map(|index| Place {
                module: module.clone(),
                index,
            }));
        }
        places
    }

    fn settled(&mut self, place: &Place) -> bool {
        let followed = self.follow(place);
        let found = match &followed {
            Followed::Found(_) => true,
            Followed::Skipped | Followed::Unresolved(_) => false,
        };
        if found {
            self.record(place, followed);
        }
        found
    }

    fn follow(&self, place: &Place) -> Followed {
        let Place { module, index } = place;
        let path = &self.globs[module][*index].import.path;
        let wanted = Wanted::only(path, Kind::Container);
        match self.located(wanted, module, Asker::OtherCrate) {
            Ok(source) => Followed::Found(source),
            Err(error) => Followed::Unresolved(format!("{error:#}")),
        }
    }

    fn record(&mut self, place: &Place, followed: Followed) {
        if let Some(globs) = self.globs.get_mut(&place.module) {
            globs[place.index].followed = followed;
        }
    }
}
