mod common;

use common::example;

#[test]
fn wasteful_idiom() {
    example(
        "wasteful-idiom",
        r#"
def stats(values, items, lists, mapping, key):
    low = sorted(values)[0]  # want "`sorted(...)[0]` sorts everything to find the smallest; `min` looks once"
    high = sorted(values)[-1]  # want "`sorted(...)[-1]` sorts everything to find the largest; `max` looks once"
    first = list(items)[0]  # want "`list(...)[0]` copies everything to read the first item"
    flat = sum(lists, [])  # want "`sum(..., [])` copies the list at every step"
    found = key in mapping.keys()  # want "`in` on `.keys()` builds a view to search"
    ordered = sorted(values, key=len)[0]  # want "`sorted(...)[0]` sorts everything"
    backwards = sorted(values, reverse=True)[0]
    return low, high, first, flat, found, ordered, backwards, sum(values), key in mapping
"#,
    );
}
