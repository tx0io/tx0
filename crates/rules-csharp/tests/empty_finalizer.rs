mod common;

use common::example;

#[test]
fn empty_finalizer() {
    example(
        "empty-finalizer",
        r#"
class Holder
{
    ~Holder() // want "the finalizer of `Holder` is empty"
    {
    }
}

class Native
{
    ~Native()
    {
        Release();
    }

    void Release() { }
}
"#,
    );
}
