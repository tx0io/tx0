use crate::common::example;

#[test]
fn redundant_closure() {
    example(
        "redundant-closure",
        r#"
fn f(v: Vec<&str>) {
    let a: Vec<_> = v.iter().map(|s| str::trim(s)).collect(); // want "only calls `str::trim`"
    let b: Vec<_> = v.iter().map(|s| Some(s)).collect(); // want "only calls `Some`"
    let c: Vec<_> = v.iter().map(|s| s.trim()).collect();
    let d: Vec<_> = v.iter().map(|s| local(s)).collect();
    let e: Vec<_> = v.iter().map(|s| str::trim(s.as_ref())).collect();
}
"#,
    );
}
