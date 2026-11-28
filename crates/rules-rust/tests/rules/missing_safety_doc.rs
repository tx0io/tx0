use crate::common::example;

#[test]
fn missing_safety_doc() {
    example(
        "missing-safety-doc",
        r#"
/// Reads a byte.
pub unsafe fn read(p: *const u8) -> u8 { // want "`read` is `unsafe` but documents no `# Safety` section"
    unsafe { *p }
}

/// Reads a byte.
///
/// # Safety
///
/// `p` must be valid for reads.
pub unsafe fn read_documented(p: *const u8) -> u8 {
    unsafe { *p }
}

pub(crate) unsafe fn internal(p: *const u8) -> u8 {
    unsafe { *p }
}

pub(crate) unsafe fn internal(p: *const u8) -> u8 {
    unsafe { *p }
}

unsafe fn private(p: *const u8) -> u8 {
    unsafe { *p }
}
"#,
    );
}
