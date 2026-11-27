mod common;

use common::example;

#[test]
fn self_assignment() {
    example(
        "self-assignment",
        r#"
name = name


class Config:
    debug = debug

    def set(self, value, other):
        value = value  # want "`value` is assigned to itself"
        value, other = value, 2  # want "`value` is assigned to itself"
        value, other = other, value
        self.value = self.value
        self.items[0] = self.items[0]
        first, *rest = (value, *other)
        if value:
            value = value.strip()
        else:
            value = value
        handler = lambda: value
        return handler
"#,
    );
}
