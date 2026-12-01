mod common;

use common::example;

#[test]
fn assert_true_with_expected() {
    example(
        "assert-true-with-expected",
        r#"
import unittest


class TestItems(unittest.TestCase):
    def test_items(self):
        items = [1, 2, 3]
        self.assertTrue(len(items), 3)  # want "`3` is taken as the failure message of `assertTrue`, not as a value to compare with"
        self.assertFalse(items == [], True)  # want "`True` is taken as the failure message of `assertFalse`, not as a value to compare with"
        self.assertTrue(items, [1, 2, 3])  # want "`[1, 2, 3]` is taken as the failure message of `assertTrue`, not as a value to compare with"
        self.assertTrue(items, "items are missing")
        self.assertTrue(items, msg)
        self.assertTrue(items, None)
        self.assertTrue(items)
        other.assertTrue(items, 3)
"#,
    );
}
