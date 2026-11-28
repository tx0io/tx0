mod common;

use common::example;

#[test]
fn discarded_result() {
    example(
        "discarded-result",
        r#"
def tidy(items, names, parts):
    sorted(items)  # want "`sorted` returns a new list, and its result is dropped here, so this does nothing"
    map(print, names)  # want "`map` is lazy, and its result is dropped here"
    ", ".join(parts)  # want "strings do not change, so the string `join` returns is lost here"
    items.sort()
    print(sorted(items))
    names.strip()
    return items
"#,
    );
}
