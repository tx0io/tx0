use crate::common::example;

#[test]
fn mutable_from_shared_reference() {
    example(
        "mutable-from-shared-reference",
        r#"
struct Cell {
    value: *mut u32,
}

impl Cell {
    fn get(&self) -> &mut u32 { // want "`get` returns `&mut` from shared references only"
        unsafe { &mut *self.value }
    }

    fn get_mut(&mut self) -> &mut u32 {
        unsafe { &mut *self.value }
    }

    fn pick<'a>(&self, out: &'a mut u32) -> &'a mut u32 {
        out
    }
}
"#,
    );
}
