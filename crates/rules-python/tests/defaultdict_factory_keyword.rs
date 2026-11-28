mod common;

use common::example;

#[test]
fn defaultdict_factory_keyword() {
    example(
        "defaultdict-factory-keyword",
        r#"
import collections
from collections import defaultdict


def groups():
    a = defaultdict(default_factory=list)  # want "`default_factory=` becomes a dict entry here, and the `defaultdict` has no factory"
    b = defaultdict(list)
    c = defaultdict(list, default_factory=1)
    d = collections.defaultdict(default_factory=int)  # want "`default_factory=` becomes a dict entry"
    e = defaultdict(list, a=[1])
    return a, b, c, d, e
"#,
    );
}
