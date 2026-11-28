use crate::common::example;

#[test]
fn newline_in_format() {
    example(
        "newline-in-format",
        r#"
use std::fmt::Write;

fn f(out: &mut String, x: u8) {
    print!("value {}\n", x); // want "`print!` with a final `\n` is `println!`"
    write!(out, "done\n").unwrap(); // want "`write!`"
    println!(""); // want "`println!` with an empty string"
    println!("{}", x);
    print!("a\n\n");
}
"#,
    );
}
