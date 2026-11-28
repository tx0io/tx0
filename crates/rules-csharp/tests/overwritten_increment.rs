mod common;

use common::example;

#[test]
fn overwritten_increment() {
    example(
        "overwritten-increment",
        r#"
class Counter
{
    private int total;

    int Next(int i)
    {
        i = i++; // want "`i = i++` assigns the old value back, so the variable does not change"
        var local = i;
        total = total--; // want "`total = total--` assigns the old value back, so the variable does not change"
        return local++; // want "the increment in `return local++` is lost"
    }

    int Field() => total++;
}
"#,
    );
}
