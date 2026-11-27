use crate::common::example;

#[test]
fn wildcard_import() {
    example(
        "wildcard-import",
        r#"
use std::collections::*; // want "`std::collections::*` imports every name"
use std::io::prelude::*;
use std::{fmt, sync::*}; // want "`std::sync::*`"

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::*;
}
"#,
    );
}
