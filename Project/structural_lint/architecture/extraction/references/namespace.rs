#[derive(Clone, Copy, Debug)]
pub enum Namespace {
    Types,
    Values,
    Constants,
    Arguments,
}

impl Namespace {
    pub fn holds_types(self) -> bool {
        match self {
            Self::Types | Self::Arguments => true,
            Self::Values | Self::Constants => false,
        }
    }

    pub fn holds_values(self) -> bool {
        match self {
            Self::Values | Self::Constants | Self::Arguments => true,
            Self::Types => false,
        }
    }

    pub fn holds_constants(self) -> bool {
        match self {
            Self::Constants | Self::Arguments => true,
            Self::Types | Self::Values => false,
        }
    }
}
