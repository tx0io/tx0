mod common;

use common::example;

#[test]
fn long_file() {
    example(
        "long-file",
        r"package p

func f() {}
",
    );
}

#[test]
fn reports_files_over_the_maximum() {
    let body = (0..1000).map(|i| format!("var v{i} = {i}\n")).collect::<Vec<_>>().concat();
    let text = format!("package p // want \"this file has 1001 lines of code, more than 1000\"\n\n{body}");
    example("long-file", &text);
}
