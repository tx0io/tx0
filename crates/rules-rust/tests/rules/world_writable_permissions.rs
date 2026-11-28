use crate::common::example;

#[test]
fn world_writable_permissions() {
    example(
        "world-writable-permissions",
        r#"
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

fn f(path: &str) {
    let p = std::fs::Permissions::from_mode(0o777); // want "mode `0o777` lets every user write"
    let f = std::fs::OpenOptions::new().mode(0o666).open(path); // want "`0o666`"
    let q = std::fs::Permissions::from_mode(0o644);
}
"#,
    );
}
