mod common;

use common::example;

#[test]
fn cached_method() {
    example(
        "cached-method",
        r#"
import functools
from functools import lru_cache


class Catalog:
    @functools.lru_cache(maxsize=None)
    def lookup(self, key):  # want "`functools.lru_cache` on the method `lookup` keeps every instance it is called on alive"
        return key

    @lru_cache
    def size(self):  # want "`functools.lru_cache` on the method `size`"
        return 0

    @staticmethod
    @lru_cache
    def parse(text):
        return text

    @functools.cached_property
    def total(self):
        return 1


@lru_cache
def helper(x):
    return x
"#,
    );
}
