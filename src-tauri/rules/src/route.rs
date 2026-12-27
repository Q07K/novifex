//! Which model gets a request. Today it is always the one the person picked.

use crate::record::About;

/// What a request is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Work,
    Notes,
    Title,
}

pub fn pick(about: &About, _purpose: Purpose) -> (&str, &str) {
    (&about.server, &about.model)
}
