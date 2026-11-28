use crate::common::example;

#[test]
fn guard_dropped_at_once() {
    example(
        "guard-dropped-at-once",
        r#"
fn f(m: &std::sync::Mutex<u32>, rw: &std::sync::RwLock<u32>) {
    let _ = m.lock().unwrap(); // want "the guard of `m.lock()` is released at once"
    let _ = rw.write(); // want "released at once"
    let _guard = m.lock().unwrap();
    let _ = m.try_lock();
    let _ = file.read(&mut buf);
    let _ = cmd!(sh, "ls").read();
    let _ = cmd!(sh, "ls").read();
    let _ = cmd!(sh, "ls").read();
}
"#,
    );
}
