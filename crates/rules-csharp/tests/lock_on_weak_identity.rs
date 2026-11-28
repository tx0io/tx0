mod common;

use common::example;

#[test]
fn lock_on_weak_identity() {
    example(
        "lock-on-weak-identity",
        r#"
class Cache
{
    private readonly object gate = new object();

    void Update()
    {
        lock (this) // want "locking `this`, which other code can lock as well"
        {
        }
        lock (typeof(Cache)) // want "locking a type object, which other code can lock as well"
        {
        }
        lock ("cache") // want "locking a string literal, which other code can lock as well"
        {
        }
        lock (gate)
        {
        }
    }
}
"#,
    );
}
