mod common;

use common::example;

#[test]
fn typevar_two_variances() {
    example(
        "typevar-two-variances",
        r#"
from typing import TypeVar

T = TypeVar("T", covariant=True, contravariant=True)  # want "a type variable cannot be both covariant and contravariant"
U = TypeVar("U", covariant=True)
V = TypeVar("V", contravariant=True, covariant=False)
"#,
    );
}
