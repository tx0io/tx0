mod common;

use common::example;

#[test]
fn assert_none_on_comparison() {
    example(
        "assert-none-on-comparison",
        r#"
import unittest


class TestCount(unittest.TestCase):
    def test_count(self):
        count = compute()
        self.assertIsNotNone(count == 0)  # want "this is `True` or `False`, never `None`, so `assertIsNotNone` always passes"
        self.assertIsNone(not count)  # want "this is `True` or `False`, never `None`, so `assertIsNone` always fails"
        self.assertIsNotNone(count)
        self.assertIsNone(count or None)
        self.assertIsNotNone(count > 0 and count < 9)  # want "never `None`"
"#,
    );
}
