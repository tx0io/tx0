use crate::common::example;

#[test]
fn alloc_result_unchecked() {
    example(
        "alloc-result-unchecked",
        r#"
use std::alloc::{Layout, alloc, alloc_zeroed, handle_alloc_error};

unsafe fn unchecked(layout: Layout) {
    let ptr = unsafe { alloc(layout) }; // want "`ptr` may be null, and nothing checks it"
    unsafe { ptr.write(1) };
}

unsafe fn unchecked_cast(layout: Layout) {
    let words = unsafe { std::alloc::alloc_zeroed(layout) as *mut u64 }; // want "`words` may be null"
    unsafe { *words = 7 };
}

unsafe fn checked(layout: Layout) -> *mut u8 {
    let ptr = unsafe { alloc(layout) };
    if ptr.is_null() {
        return std::ptr::null_mut();
    }
    ptr
}

unsafe fn handled(layout: Layout) {
    let ptr = unsafe { alloc_zeroed(layout) };
    if ptr.is_null() {
        handle_alloc_error(layout);
    }
    unsafe { ptr.write(0) };
}

unsafe fn wrapped(layout: Layout) -> Option<std::ptr::NonNull<u8>> {
    let ptr = unsafe { alloc(layout) };
    std::ptr::NonNull::new(ptr)
}

unsafe fn returned(layout: Layout) -> *mut u8 {
    let ptr = unsafe { alloc(layout) };
    ptr
}

fn custom(arena: &mut Arena) {
    let ptr = arena.alloc(16);
    ptr.touch();
}
"#,
    );
}
