use crate::common::example;

#[test]
fn pointer_in_pointer() {
    example(
        "pointer-in-pointer",
        r#"
use std::rc::Rc;

fn f(
    a: Box<Box<u32>>, // want "`Box<Box<..>>` allocates twice"
    b: Rc<Box<[u8]>>, // want "`Rc<Box<..>>` allocates twice"
    c: Box<Box<dyn Fn()>>,
) {
}
"#,
    );
}
