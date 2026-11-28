use crate::common::example;

#[test]
fn path_join_absolute() {
    example(
        "path-join-absolute",
        r#"
use std::path::Path;

fn f(base_dir: &Path, parts: &[&str]) {
    let a = base_dir.join("/config.toml"); // want "joining `/config.toml` replaces the path"
    let b = base_dir.join("config.toml");
    let c = parts.join("/");
}
"#,
    );
}
