mod common;

use common::example;

#[test]
fn recursive_property() {
    example(
        "recursive-property",
        r#"
class Order
{
    private int total;

    public int Total
    {
        get { return Total; } // want "the accessor of `Total` reads `Total` itself, which recurses forever"
        set { Total = value; } // want "the accessor of `Total` assigns `Total` itself, which recurses forever"
    }

    public int Count => Count; // want "the accessor of `Count` reads `Count` itself, which recurses forever"

    public int Fine
    {
        get { return total; }
        set { total = value; }
    }

    public Order Next => this;
    public int Same(Order other) => other.Total;
}
"#,
    );
}
