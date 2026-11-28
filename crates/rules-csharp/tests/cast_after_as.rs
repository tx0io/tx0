mod common;

use common::example;

#[test]
fn cast_after_as() {
    example(
        "cast-after-as",
        r#"
class Shapes
{
    double Radius(object shape)
    {
        var a = (shape as Circle).Radius; // want "`shape as Circle` is used without a null check"
        var b = (shape as Circle)?.Radius ?? 0;
        return shape is Circle c ? c.Radius + a + b : 0;
    }
}

class Circle
{
    public double Radius;
}
"#,
    );
}
