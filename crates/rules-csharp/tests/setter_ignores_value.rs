mod common;

use common::example;

#[test]
fn setter_ignores_value() {
    example(
        "setter-ignores-value",
        r#"
class Customer
{
    private string name;
    private string city;

    public string Name
    {
        get => name;
        set { name = city; } // want "the setter of `Name` never uses `value`"
    }

    public string City
    {
        get => city;
        set => city = value;
    }

    public int Version
    {
        get => 1;
        set { throw new System.NotSupportedException(); }
    }
}
"#,
    );
}
