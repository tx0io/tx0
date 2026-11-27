mod common;

use common::example;

#[test]
fn removed_numpy_alias() {
    example(
        "removed-numpy-alias",
        r#"
import numpy
import numpy as np


def convert(values):
    a = np.array(values, dtype=np.int)  # want "NumPy 1.24 removed `numpy.int`; use the builtin `int`"
    b = values.astype(np.float)  # want "NumPy 1.24 removed `numpy.float`; use the builtin `float`"
    c = np.int64(1)
    d = np.float32(2)
    e = numpy.int(3)  # want "NumPy 1.24 removed `numpy.int`"
    f = np.bool_(True)
    g = other.int
    return a, b, c, d, e, f, g
"#,
    );
}
