mod common;

use common::example;

#[test]
fn numpy_removed_alias() {
    example(
        "numpy-removed-alias",
        r#"
import numpy as np


def convert(values):
    a = np.array(values, dtype=np.int)  # want "NumPy 1.24 removed `numpy.int`; use the builtin `int`"
    b = values.astype(np.float)  # want "NumPy 1.24 removed `numpy.float`; use the builtin `float`"
    c = np.int64(1)
    d = np.float32(2)
    return a, b, c, d
"#,
    );
}
