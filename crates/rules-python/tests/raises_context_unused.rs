mod common;

use common::example;

#[test]
fn raises_context_unused() {
    example(
        "raises-context-unused",
        r#"
import pytest


def test_parse(parse):
    pytest.raises(ValueError)  # want "used as a statement, this checks nothing"
    parse("x")
    pytest.raises(ValueError, parse, "x")
    with pytest.raises(ValueError):
        parse("y")
"#,
    );
}
