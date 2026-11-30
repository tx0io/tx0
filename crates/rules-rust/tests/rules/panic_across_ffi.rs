use crate::common::example;

#[test]
fn panic_across_ffi() {
    example(
        "panic-across-ffi",
        r#"
#[unsafe(no_mangle)]
pub extern "C" fn parse_port(text: *const u8, len: usize) -> u16 {
    let bytes = unsafe { std::slice::from_raw_parts(text, len) };
    let text = std::str::from_utf8(bytes).unwrap(); // want "`unwrap` in `extern fn parse_port` aborts the process"
    assert!(!text.is_empty());
    text.parse().expect("a port") // want "`expect` in `extern fn parse_port`"
}

pub extern "C" fn guarded(value: u32) -> i32 {
    let result = std::panic::catch_unwind(|| {
        let parsed: u32 = value.to_string().parse().unwrap();
        parsed
    });
    match result {
        Ok(_) => 0,
        Err(_) => -1,
    }
}

pub extern "C-unwind" fn may_unwind(value: Option<u32>) -> u32 {
    value.unwrap()
}

pub extern "Rust" fn rust_abi(value: Option<u32>) -> u32 {
    value.unwrap()
}

pub fn plain(value: Option<u32>) -> u32 {
    value.unwrap()
}

pub extern "C" fn nested_item(value: u32) -> u32 {
    fn helper(v: Option<u32>) -> u32 {
        v.unwrap()
    }
    debug_assert!(value > 0);
    helper(Some(value))
}

pub extern "C" fn conventions(env: *mut *const JniTable, state: &std::sync::Mutex<u32>) {
    let new_ref = unsafe { (**env).NewGlobalRef.unwrap() };
    *state.lock().unwrap() += 1;
}

pub extern "C" fn stub(_fd: i32) -> i32 {
    panic!("not supported on this target")
}

#[cfg(test)]
mod tests {
    extern "C" fn callback(value: Option<u32>) -> u32 {
        value.unwrap()
    }
}

unsafe extern "C" {
    fn declared(value: u32) -> u32;
}
"#,
    );
}
