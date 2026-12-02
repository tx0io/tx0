mod common;

use common::example;

#[test]
fn dict_unpacked_as_pairs() {
    example(
        "dict-unpacked-as-pairs",
        r#"
import os


def configure(target, **options):
    for name, value in options:  # want "iterating over the keyword arguments `options` gives its keys, not pairs of keys and values"
        setattr(target, name, value)
    limits = {"alpha": 1, "beta": 2}
    for key, value in limits:  # want "iterating over the dict `limits` gives its keys, not pairs of keys and values"
        print(key, value)
    pairs = [(k, v) for k, v in os.environ]  # want "iterating over the mapping `os.environ` gives its keys, not pairs of keys and values"
    for key, value in options.items():
        print(key, value)
    codes = {"ab": 1}
    for first, second in codes:
        print(first, second)
    for key, value in other:
        print(key, value)
    rebound = {"alpha": 1}
    rebound = list(rebound.items())
    for key, value in rebound:
        print(key, value)
    return pairs
"#,
    );
}
