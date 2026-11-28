use crate::common::example;

#[test]
fn partial_eq_defines_ne() {
    example(
        "partial-eq-defines-ne",
        r#"
struct A(u32);

impl PartialEq for A {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }

    fn ne(&self, other: &Self) -> bool { // want "`ne` is defined next to `eq`"
        self.0 != other.0
    }
}
"#,
    );
}
