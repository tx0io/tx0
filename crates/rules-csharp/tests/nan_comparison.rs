mod common;

use common::example;

#[test]
fn nan_comparison() {
    example(
        "nan-comparison",
        r#"
class Numbers
{
    bool Check(double x, float y)
    {
        if (x == double.NaN) // want "comparing with `double.NaN` is always false"
        {
            return false;
        }
        return y != float.NaN || double.IsNaN(x); // want "comparing with `float.NaN` is always true"
    }
}
"#,
    );
}
