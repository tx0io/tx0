use crate::common::example;

#[test]
fn get_then_is_some() {
    example(
        "get-then-is-some",
        r#"
use std::collections::HashMap;

fn f(m: &HashMap<String, u8>, v: &[u8], k: &String) -> bool {
    m.get(k).is_some() || m.get(&"x".to_string()).is_some() || v.get(3).is_some() // want "`contains_key` checks this directly"
}
"#,
    );
}
