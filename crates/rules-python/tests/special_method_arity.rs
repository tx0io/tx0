mod common;

use common::example;

#[test]
fn special_method_arity() {
    example(
        "special-method-arity",
        r#"
class Resource:
    def __enter__(self):
        return self

    def __exit__(self):  # want "Python calls `__exit__` with 4 arguments counting `self`, but it takes 1"
        return False

    def __eq__(self, other, strict):  # want "Python calls `__eq__` with 2 arguments counting `self`, but it takes 3"
        return strict

    def __len__(self):
        return 0

    def __getitem__(self, key, default=None):
        return default

    def __get__(self, instance, owner=None):
        return self

    def __setitem__(self, *args):
        pass


def __len__(self, extra):
    return extra
"#,
    );
}
