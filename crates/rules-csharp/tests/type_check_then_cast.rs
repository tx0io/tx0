mod common;

use common::example;

#[test]
fn type_check_then_cast() {
    example(
        "type-check-then-cast",
        r#"
class Shapes
{
    double Radius(object shape)
    {
        if (shape is Circle)
        {
            return ((Circle)shape).Radius; // want "the value was already tested for this type"
        }
        if (shape is Circle c)
        {
            return c.Radius;
        }
        return 0;
    }
}

class Circle
{
    public double Radius;
}
"#,
    );
}
