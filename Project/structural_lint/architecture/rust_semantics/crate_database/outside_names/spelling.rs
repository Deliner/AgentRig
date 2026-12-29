#[derive(Clone, Copy)]
pub(super) enum Spelling {
    Lower,
    Camel,
    Upper,
}

impl Spelling {
    pub fn of(name: &str) -> Self {
        let letters = name.trim_prefix("r#").trim_start_matches('_');
        let capital = letters.starts_with(char::is_uppercase);
        let small = letters.contains(char::is_lowercase);
        match (capital, small) {
            (false, _) => Self::Lower,
            (true, true) => Self::Camel,
            (true, false) => Self::Upper,
        }
    }

    pub fn is_camel(self) -> bool {
        match self {
            Self::Camel => true,
            Self::Lower | Self::Upper => false,
        }
    }
}
