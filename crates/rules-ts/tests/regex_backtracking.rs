mod common;

use common::example;

#[test]
fn regex_exponential_backtracking() {
    example(
        "regex-exponential-backtracking",
        r#"
const a = /^(\w+\s?)*$/; // want "exponential time"
const b = new RegExp("(a|a)*b"); // want "exponential time"
const c = /(a+)+/;
const d = /^(\S+\s+)*x$/;
const e = /(a+)+b/y; // want "exponential time"
const markdown = {
  escapes: /\\(?:[\\*_`])/,
  tokenizer: { root: [[/\*([^\\*]|@escapes)+\*/, "strong"]] },
};
const plain = { root: [[/^([^\\*]|@escapes)+!$/, "strong"]] }; // want "exponential time"
"#,
    );
}

#[test]
fn regex_polynomial_backtracking() {
    example(
        "regex-polynomial-backtracking",
        r#"
const a = /x\s*\s*$/; // want "quadratic time"
const b = /\s+$/;
"#,
    );
}

#[test]
fn regex_backtracking_on_input() {
    example(
        "regex-backtracking-on-input",
        r#"
const NAME = /^(\w+\s?)*$/; // want "request input from `req.query.name`"
function handler(req, res) {
  const name = req.query.name;
  return NAME.test(name);
}
function local(text) {
  return /^(a|a)*$/.test(text);
}
"#,
    );
}
