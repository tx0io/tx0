mod common;

use common::example;

#[test]
fn isclose_without_abs_tol() {
    example(
        "isclose-without-abs-tol",
        r#"
import math


def near(x, y):
    a = math.isclose(x, 0)  # want "relative to zero no difference is allowed, so only exact zero is close"
    b = math.isclose(0.0, y)  # want "relative to zero no difference is allowed"
    c = math.isclose(x, 0, abs_tol=1e-9)
    d = math.isclose(x, y)
    return a, b, c, d
"#,
    );
}
