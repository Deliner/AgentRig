#[derive(Clone, Copy)]
pub(super) enum Subject {
    Read,
    Change,
}

#[derive(Clone, Copy)]
pub(super) enum Carrier {
    Result,
    Option,
    Error,
}

#[derive(Clone, Copy)]
pub(super) struct Outcome {
    pub(super) subject: Subject,
    pub(super) carrier: Carrier,
}

impl Outcome {
    pub(super) fn of(subject: Subject) -> Self {
        Self {
            subject,
            carrier: Carrier::Result,
        }
    }

    pub(super) fn carried_by(self, carrier: Carrier) -> Self {
        Self { carrier, ..self }
    }

    pub(super) fn emptied(self) -> bool {
        match self.carrier {
            Carrier::Result | Carrier::Error => false,
            Carrier::Option => true,
        }
    }

    pub(super) fn lost_when_iterated(self) -> bool {
        match self.carrier {
            Carrier::Result | Carrier::Option => true,
            Carrier::Error => false,
        }
    }

    pub(super) fn failure(self) -> &'static str {
        match self.carrier {
            Carrier::Result => "Err",
            Carrier::Option => "None",
            Carrier::Error => "Some",
        }
    }

    pub(super) fn success(self) -> &'static str {
        match self.carrier {
            Carrier::Result => "Ok",
            Carrier::Option => "Some",
            Carrier::Error => "None",
        }
    }
}
