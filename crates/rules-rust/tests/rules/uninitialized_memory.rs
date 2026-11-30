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
    let e = unsafe { MaybeUninit::<u64>::uninit().assume_init() }; // want "never written"
    // An array of `MaybeUninit` is initialized whatever its bytes are.
    let headers: [MaybeUninit<u8>; 16] = unsafe { MaybeUninit::<[MaybeUninit<u8>; 16]>::uninit().assume_init() };
    let more: [MaybeUninit<u8>; 4] = unsafe { MaybeUninit::<[mem::MaybeUninit<u8>; 4]>::uninit().assume_init() };
    let _ = (headers, more);
    (a, b + d + e)
}
"#,
    );
}
