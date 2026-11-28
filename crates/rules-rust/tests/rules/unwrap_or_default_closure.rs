use crate::common::example;

#[test]
fn default_by_closure() {
    example(
        "default-by-closure",
        r#"
use std::collections::HashMap;

fn f(o: Option<Vec<u8>>, m: &mut HashMap<u8, Vec<u8>>) -> Vec<u8> {
    m.entry(1).or_insert_with(Vec::new).push(2); // want "`or_default()` says this by name"
    o.unwrap_or_else(Vec::new) // want "`unwrap_or_default()` says this by name"
}
"#,
    );
}
