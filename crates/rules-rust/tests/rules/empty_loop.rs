use crate::common::example_where_comments_matter;

#[test]
fn empty_loop() {
    example_where_comments_matter(
        "empty-loop",
        r#"
fn halt() -> ! {
    loop {} // want "spins forever"
}

fn wait() -> ! {
    loop {
        std::thread::park();
    }
}
"#,
    );
}
