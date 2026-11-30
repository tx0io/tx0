use crate::common::example;

#[test]
fn panic_in_drop() {
    example(
        "panic-in-drop",
        r#"
struct Pool {
    slots: std::sync::Mutex<Vec<u32>>,
    id: u32,
}

impl Drop for Pool {
    fn drop(&mut self) {
        let mut slots = self.slots.lock().unwrap(); // want "`unwrap` in `drop` aborts the process"
        slots.push(self.id);
        assert_eq!(slots.len(), 1);
    }
}

struct Child {
    process: Option<std::process::Child>,
}

impl Drop for Child {
    fn drop(&mut self) {
        let mut process = self.process.take().unwrap();
        process.wait().expect("the child exits"); // want "`expect` in `drop`"
    }
}

struct Careful(std::sync::Mutex<u32>);

impl Drop for Careful {
    fn drop(&mut self) {
        if std::thread::panicking() {
            return;
        }
        *self.0.lock().unwrap() = 0;
    }
}

struct Lenient(std::sync::Mutex<u32>);

impl std::ops::Drop for Lenient {
    fn drop(&mut self) {
        if let Ok(mut value) = self.0.lock() {
            *value = 0;
        }
        debug_assert!(true);
    }
}

struct Other(Option<u32>);

impl Other {
    fn drop(&mut self) {
        self.0.unwrap();
    }
}

impl Clone for Other {
    fn clone(&self) -> Self {
        Other(Some(self.0.unwrap()))
    }
}
"#,
    );
}
