use crate::common::example;

#[test]
fn module_named_like_parent() {
    example(
        "module-named-like-parent",
        r#"
mod config {
    mod config {} // want "the module `config` is inside a module of the same name"
    mod parse {}
}
"#,
    );
}
