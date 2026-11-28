use crate::common::example;

#[test]
fn vec_repeat_shares_pointer() {
    example(
        "vec-repeat-shares-pointer",
        r#"
use std::sync::{Arc, Mutex};

fn f() -> Vec<Arc<Mutex<u32>>> {
    let shared = vec![Arc::new(Mutex::new(0)); 4]; // want "every element is a clone of one `Arc`"
    let plain = vec![0; 4];
    shared
}
"#,
    );
}
