mod common;

use common::example;

#[test]
fn duplicate_dict_key() {
    example(
        "duplicate-dict-key",
        r#"
def table(name, other):
    return [
        {"a": 1, "b": 2, "a": 3},  # want "is given again, so its earlier value is lost"
        {'x': 1, "x": 2},  # want "is given again"
        {"ab": 1, "a" "b": 2},  # want "is given again"
        {"\x41": 1, "A": 2},  # want "is given again"
        {1: "one", 1.0: "also one"},  # want "the key `1.0` is given again"
        {True: "yes", 1: "one"},  # want "the key `1` is given again"
        {0x10: 1, 16: 2},  # want "the key `16` is given again"
        {-1: 1, -1: 2},  # want "the key `-1` is given again"
        {None: 1, None: 2},  # want "the key `None` is given again"
        {"a": 1, **other, "a": 2},  # want "is given again"
        {b"a": 1, "a": 2},
        {name: 1, name: 2},
        {1: 1, 2: 2, 1.5: 3},
        {f"{name}": 1, f"{name}": 2},
    ]
"#,
    );
}
