use crate::common::example;

#[test]
fn mismatched_shared_cell() {
    example(
        "mismatched-shared-cell",
        r#"
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

struct State {
    a: Rc<Mutex<u32>>, // want "`Rc<Mutex>` locks data that never leaves its thread"
    b: Arc<RefCell<u32>>, // want "cannot be shared between threads"
    c: Arc<Mutex<u32>>,
    d: Rc<RefCell<u32>>,
}
"#,
    );
}
