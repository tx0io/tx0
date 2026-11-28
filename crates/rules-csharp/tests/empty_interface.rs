mod common;

use common::example;

#[test]
fn empty_interface() {
    example(
        "empty-interface",
        r#"
interface IMarker // want "the interface `IMarker` declares no members"
{
}

interface ICombined : System.IDisposable, System.ICloneable
{
}

interface IShape
{
    double Area();
}
"#,
    );
}
