use crate::common::example;

#[test]
fn fixed_temp_path() {
    example(
        "fixed-temp-path",
        r#"
fn f() {
    let a = std::fs::File::create("/tmp/app.log"); // want "`/tmp/app.log` is a fixed name"
    let b = std::fs::write("/var/tmp/cache", b"x"); // want "fixed name"
    let dir = std::env::temp_dir();
    let doc = "/tmp/ is where files go";
    let under = path.starts_with("/var/tmp/");
}
"#,
    );
}
