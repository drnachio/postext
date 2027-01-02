impl From<std::fmt::Error> for crate::Error {
    fn from(_: std::fmt::Error) -> Self {
        Self::Export("invalid drawing coordinate".into())
    }
}

pub(super) use crate::xml::{Number, Xml};
