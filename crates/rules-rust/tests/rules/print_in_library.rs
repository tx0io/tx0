use crate::common::example;

#[test]
fn print_in_library() {
    example(
        "print-in-library",
        r#"
pub fn load(path: &str) {
    println!("loading {}", path); // want "`println!` writes to the terminal"
    eprintln!("warning"); // want "`eprintln!`"
}
"#,
    );
}
