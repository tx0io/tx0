mod common;

use common::example;

#[test]
fn lock_on_new_object() {
    example(
        "lock-on-new-object",
        r#"
class Counter
{
    private int count;
    private readonly object gate = new();

    void Add()
    {
        lock (new object()) // want "this lock is a new object each time, so it excludes no other thread"
        {
            count++;
        }
        lock (gate)
        {
            count++;
        }
    }
}
"#,
    );
}
