mod common;

use common::example;

#[test]
fn uncalled_private_method() {
    example(
        "uncalled-private-method",
        r#"
class Store:
    def __recompute(self):  # want "the private method `__recompute` is never called"
        return 1

    def __flush(self):
        return 2

    def save(self):
        return self.__flush()

    def __len__(self):
        return 0

    def _helper(self):
        return 3

    def __mangled(self):
        return 4

    def use(self):
        return getattr(self, "_Store__mangled")()
"#,
    );
}
