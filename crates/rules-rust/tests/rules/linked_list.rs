use crate::common::example;

#[test]
fn linked_list() {
    example(
        "linked-list",
        r#"
use std::collections::{LinkedList, VecDeque};

fn f(a: LinkedList<u32>, b: VecDeque<u32>) {} // want "`LinkedList` is slower"
"#,
    );
}
