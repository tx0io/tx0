mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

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

#[test]
fn wasteful_idiom_eager_any_all() {
    example(
        "wasteful-idiom",
        r#"
def check(items):
    if any([x > 0 for x in items]):  # want "`any` builds this whole list before it tests the first item"
        return all([x for x in items])  # want "`all` builds this whole list"
    return any(x > 0 for x in items) or any(items)
"#,
    );
    assert_eq!(
        fixed("wasteful-idiom", "ok = all([x for x in y])\n"),
        ("ok = all(x for x in y)\n".to_owned(), vec![Applicability::Unsafe])
    );
}
