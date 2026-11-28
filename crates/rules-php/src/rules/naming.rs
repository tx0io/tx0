//! What the naming rules share: how names are split into words.

/// Whether a name is written in `StudlyCaps`: starts with an uppercase letter and has no
/// underscores.
pub(crate) fn studly(name: &str) -> bool {
    name.chars().next().is_some_and(|c| c.is_ascii_uppercase()) && !name.contains('_')
}

/// Whether a name is written in camelCase: starts with a lowercase letter and has no
/// underscores.
pub(crate) fn camel(name: &str) -> bool {
    name.chars().next().is_some_and(|c| c.is_ascii_lowercase()) && !name.contains('_')
}

/// Whether a name is written in uppercase with underscores.
pub(crate) fn upper(name: &str) -> bool {
    !name.chars().any(|c| c.is_ascii_lowercase())
}
