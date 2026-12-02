use tx0_rule::testing::{Setup, run_as};
use tx0_rust_rules::pack_with;

use crate::common::{example_from, rule};

const TEXT: &str = r#"
fn f(o: Option<u32>) -> bool {
    o.map_or(false, |x| x > 1) // want "`is_some_and` says this by name"
        || o.map_or(true, |x| x == 0) // want "`is_none_or` says this by name"
        || o.map_or(0, |x| x) > 2
}
"#;

#[test]
fn map_or_with_bool() {
    example_from(
        "map-or-with-bool",
        "82",
        r#"
fn f(o: Option<u32>) -> bool {
    o.map_or(false, |x| x > 1) // want "`is_some_and` says this by name"
        || o.map_or(true, |x| x == 0) // want "`is_none_or` says this by name"
        || o.map_or(0, |x| x) > 2
}
"#,
    );
}

/// `is_some_and` came with Rust 1.70 and `is_none_or` with 1.82; a crate without a known
/// oldest Rust may build with an older one.
#[test]
fn map_or_with_bool_follows_the_oldest_rust() {
    let count = |minor: Option<&str>| {
        let setup = Setup { path: "a.rs", project: minor, ..Setup::default() };
        run_as(&pack_with(Vec::new()), rule("map-or-with-bool").as_ref(), TEXT, &setup).findings.len()
    };
    assert_eq!(count(Some("85")), 2);
    assert_eq!(count(Some("70")), 1);
    assert_eq!(count(Some("56")), 0, "edition 2021 alone");
    assert_eq!(count(Some("")), 0);
    assert_eq!(count(None), 0);
}
