mod common;

use common::example;

#[test]
fn callback_arity_mismatch() {
    example(
        "callback-arity-mismatch",
        r#"
def order(items, pairs, values):
    a = sorted(items, key=lambda: 0)  # want "`sorted` calls this lambda with 1 argument, which it does not take"
    b = list(map(lambda x, y: x + y, values))  # want "`map` calls this lambda with 1 argument"
    c = list(filter(lambda a, b: a, values))  # want "`filter` calls this lambda with 1 argument"
    items.sort(key=lambda a, b: a)  # want "`sort` calls this lambda with 1 argument"
    d = sorted(items, key=lambda x: x.name)
    e = list(map(lambda x, y: x + y, values, pairs))
    f = max(items, key=lambda x, default=0: x)
    return a, b, c, d, e, f
"#,
    );
}
