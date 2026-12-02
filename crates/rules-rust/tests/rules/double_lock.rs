use crate::common::example;

#[test]
fn same_lock_taken_twice() {
    example(
        "same-lock-taken-twice",
        r#"
use std::sync::Mutex;

fn f(m: &Mutex<Vec<usize>>) {
    m.lock().unwrap().push(m.lock().unwrap().len()); // want "`m` is locked again while the guard"
    let n = m.lock().unwrap().len();
    m.lock().unwrap().push(n);
    // the condition's guard is dropped before the message is formatted
    assert!(m.lock().unwrap().len() <= 6, "{:?}", m.lock().unwrap());
    debug_assert!(m.lock().unwrap().is_empty(), "{:?}", m.lock().unwrap());
    // both operands of assert_eq! stay alive while it compares and formats
    assert_eq!(m.lock().unwrap().len(), m.lock().unwrap().len()); // want "`m` is locked again while the guard"
    assert!(n > 0, "{:?} {:?}", m.lock().unwrap(), m.lock().unwrap()); // want "`m` is locked again while the guard"
}
"#,
    );
}

#[test]
fn lock_accessors_that_return_data_are_not_mutexes() {
    // uv: `lock()` returns the lockfile, and the file names no lock type
    example(
        "same-lock-taken-twice",
        r"
fn export(target: &Workspace) -> usize {
    target.lock().packages().len() + target.lock().requirements().len()
}
",
    );
}
