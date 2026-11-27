mod common;

use common::example;

#[test]
fn method_without_self() {
    example(
        "method-without-self",
        r#"
class Counter:
    def reset():  # want "the method `reset` has no parameter for the instance, so calling it raises `TypeError`"
        return 0

    def keyed(*, key):  # want "the method `keyed` has no parameter"
        return key

    @staticmethod
    def make():
        return Counter()

    def flexible(*args):
        return args

    def normal(self):
        return self


def helper():
    return 1
"#,
    );
}
