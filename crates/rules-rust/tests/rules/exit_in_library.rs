use crate::common::example;

#[test]
fn exit_in_library() {
    example(
        "exit-in-library",
        r#"
pub fn load(ok: bool) {
    if !ok {
        std::process::exit(1); // want "`process::exit` ends the program"
    }
    exit(2);
}
"#,
    );
}
