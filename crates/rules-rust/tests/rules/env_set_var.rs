use crate::common::example;

#[test]
fn environment_changed_at_run_time() {
    example(
        "environment-changed-at-run-time",
        r#"
fn f() {
    std::env::set_var("RUST_LOG", "debug"); // want "`set_var` changes the process environment"
    let v = std::env::var("HOME");
}
"#,
    );
}
