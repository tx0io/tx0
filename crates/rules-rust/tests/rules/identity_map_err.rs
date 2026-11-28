use crate::common::example;

#[test]
fn map_err_identity() {
    example(
        "map-err-identity",
        r#"
fn f(r: Result<u32, String>) -> Result<u32, String> {
    let a = r.clone().map_err(|e| e); // want "`map_err` maps the error to itself"
    r.map_err(|e| e.to_uppercase())
}
"#,
    );
}
