use crate::common::example;

#[test]
fn atomic_load_then_store() {
    example(
        "atomic-load-then-store",
        r#"
use std::sync::atomic::{AtomicU32, Ordering};

fn f(hits: &AtomicU32, other: &AtomicU32) {
    hits.store(hits.load(Ordering::SeqCst) + 1, Ordering::SeqCst); // want "`hits` is loaded and stored in two steps"
    other.store(hits.load(Ordering::SeqCst), Ordering::SeqCst);
}
"#,
    );
}
