mod common;

use common::example;

#[test]
fn parametrize_argument_repeated() {
    example(
        "parametrize-argument-repeated",
        r#"
import pytest
from pytest import mark


@pytest.mark.parametrize("value", [1, 2])  # want "the test is already parametrized by `value`, so pytest refuses to collect it"
@pytest.mark.parametrize("value", [3, 4])
def test_value(value):
    assert value


@mark.parametrize(["mode", "size"], [("r", 1)])  # want "the test is already parametrized by `size`, so pytest refuses to collect it"
@pytest.mark.parametrize("size, count", [(1, 2)])
def test_mode(mode, size, count):
    assert mode


@pytest.mark.parametrize("a,a", [(1, 2)])  # want "the test is already parametrized by `a`, so pytest refuses to collect it"
def test_twice(a):
    assert a


@pytest.mark.parametrize("x", [1, 2])
@pytest.mark.parametrize("y", [3, 4])
def test_product(x, y):
    assert x < y


@other.parametrize("x", [1])
@other.parametrize("x", [2])
def test_other(x):
    assert x
"#,
    );
}
