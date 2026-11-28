use crate::common::example;

#[test]
fn leftover_dbg() {
    example(
        "leftover-dbg",
        r#"
fn f(x: u32) -> u32 {
    let y = dbg!(x * 2); // want "`dbg!` prints to standard error"
    dbg!(); // want "`dbg!`"
    y
}

#[test]
fn t() {
    dbg!(1);
}
"#,
    );
}
