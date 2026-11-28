mod common;

use common::example;

#[test]
fn regex_exponential_backtracking() {
    example(
        "regex-exponential-backtracking",
        r#"
import re

a = re.compile(r"^(\w+\s?)*$")  # want "exponential time"
b = re.fullmatch(r"(a|a)*", text)  # want "exponential time"
c = re.search(r"(a+)+", text)
d = re.match(r"^(\S+\s+)*x$", text)
"#,
    );
}

#[test]
fn regex_polynomial_backtracking() {
    example(
        "regex-polynomial-backtracking",
        r#"
import re

a = re.search(r"x\s*\s*$", text)  # want "quadratic time"
b = re.match(r"\s+$", text)
"#,
    );
}

#[test]
fn regex_backtracking_on_input() {
    example(
        "regex-backtracking-on-input",
        r#"
import re
from flask import request

def view():
    name = request.args.get("name")
    return re.match(r"^(\w+\s?)*$", name)  # want "request input from `request.args.get("

def local(text):
    return re.match(r"^(\w+\s?)*$", text)
"#,
    );
}
