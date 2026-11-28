mod common;

use common::example;

#[test]
fn integer_division() {
    example(
        "integer-division",
        r#"
class Ratio
{
    void Compute(int done, int total)
    {
        double ratio = done / total; // want "`done / total` divides integers and drops the fraction before it is stored"
        double half = 1 / 2; // want "`1 / 2` divides integers and drops the fraction before it is stored"
        double right = (double)done / total;
        int whole = done / total;
        ratio = done / 3; // want "`done / 3` divides integers and drops the fraction before it is stored"
    }
}
"#,
    );
}
