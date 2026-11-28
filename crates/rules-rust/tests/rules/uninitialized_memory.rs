use crate::common::example;

#[test]
fn uninitialized_memory() {
    example(
        "uninitialized-memory",
        r#"
use std::mem::{self, MaybeUninit};

fn f() -> (u32, u64) {
    let a: u32 = unsafe { mem::uninitialized() }; // want "never written"
    let b: u64 = unsafe { MaybeUninit::uninit().assume_init() }; // want "never written"
    let mut c = MaybeUninit::<u64>::uninit();
    c.write(1);
    let d = unsafe { c.assume_init() };
    (a, b + d)
}
"#,
    );
}
