mod common;

use common::example;

#[test]
fn nan_equality() {
    example(
        "nan-equality",
        r#"
import math
import numpy as np


def clean(value, values):
    if value == float("nan"):  # want "a comparison with NaN using `==` or `!=` is always false"
        return None
    if value != math.nan:  # want "is always true"
        return value
    if np.nan == values[0]:  # want "is always false"
        return 0
    if math.isnan(value) or value == float("inf"):
        return 1
"#,
    );
}
