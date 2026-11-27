//! Rules about the shape of statements and expressions: nesting, chains, switches and
//! constructs that add nothing.

mod common;
mod fixes;

use common::example;
use tx0_diagnostics::Applicability::{Safe, Unsafe};
use tx0_ts::Dialect;

#[test]
fn nested_conditional_expression() {
    example(
        "nested-conditional-expression",
        r#"
function size(n: number) {
  const label = n > 100 ? "big" : n > 10 ? "medium" : "small"; // want "nested in another"
  const plain = n > 1 ? "many" : "one";
  const inArray = n > 1 ? [n > 2 ? 1 : 2] : [];
  return label + plain + inArray;
}
"#,
    );
}

#[test]
fn switch_in_switch() {
    example(
        "switch-in-switch",
        r#"
function route(a: number, b: number) {
  switch (a) {
    case 1:
      switch (b) { // want "this switch is nested in a case of another"
        case 2:
          return 3;
      }
      break;
    case 2:
      return [b].map((x) => {
        switch (x) {
          case 1:
            return 1;
        }
        return 0;
      });
  }
  return 0;
}
"#,
    );
}

#[test]
fn template_in_template() {
    example(
        "template-in-template",
        r#"
function render(name: string, count: number) {
  const a = `Hello ${count > 1 ? `${count} people` : name}`; // want "nested in a substitution"
  const b = `Hello ${name}`;
  const c = `List: ${[1, 2].map((n) => `${n}`).join()}`;
  return a + b + c;
}
"#,
    );
}

#[test]
fn collapsible_if() {
    example(
        "collapsible-if",
        r#"
function check(a: boolean, b: boolean) {
  if (a) {
    if (b) { // want "can be merged with the enclosing one"
      return 1;
    }
  }
  if (a)
    if (b) return 2; // want "can be merged with the enclosing one"
  if (a) {
    if (b) {
      return 3;
    } else {
      return 4;
    }
  }
  if (a) {
    if (b) {
      return 5;
    }
  } else {
    return 6;
  }
  if (a) {
    if (b) {
      return 7;
    }
    return 8;
  }
  return 0;
}
"#,
    );
}

#[test]
fn lonely_if_in_else() {
    example(
        "lonely-if-in-else",
        r#"
function check(a: boolean, b: boolean) {
  if (a) {
    return 1;
  } else {
    if (b) { // want "write `else if`"
      return 2;
    }
  }
  if (a) {
    return 3;
  } else {
    if (b) {
      return 4;
    }
    return 5;
  }
}
"#,
    );
    let (out, applicabilities) =
        fixes::fixed("lonely-if-in-else", "if (a) {\n  x();\n} else {\n  if (b) {\n    y();\n  }\n}\n");
    assert_eq!(out, "if (a) {\n  x();\n} else if (b) {\n    y();\n  }\n");
    assert_eq!(applicabilities, [Safe]);
}

#[test]
fn else_if_without_else() {
    example(
        "else-if-without-else",
        r#"
function kind(n: number) {
  if (n > 10) {
    return "big";
  } else if (n > 5) { // want "this if-else-if chain ends without `else`"
    return "medium";
  }
  if (n > 1) {
    return "some";
  } else if (n > 0) {
    return "one";
  } else {
    return "none";
  }
}
"#,
    );
}

#[test]
fn switch_without_default() {
    example(
        "switch-without-default",
        r#"
function name(n: number) {
  switch (n) { // want "this switch has no `default` clause"
    case 1:
      return "one";
  }
  switch (n) {
    case 2:
      return "two";
    default:
      return "other";
  }
}
"#,
    );
}

#[test]
fn default_before_case() {
    example(
        "default-before-case",
        r#"
function name(n: number) {
  switch (n) {
    default: // want "`default` comes before other cases"
      return "other";
    case 1:
      return "one";
  }
}
function last(n: number) {
  switch (n) {
    case 1:
      return "one";
    default:
      return "other";
  }
}
"#,
    );
}

#[test]
fn tiny_switch() {
    example(
        "tiny-switch",
        r#"
function name(n: number) {
  switch (n) { // want "this switch has one clause"
    case 1:
      return "one";
  }
  switch (n) { // want "this switch has two clauses"
    case 1:
      return "one";
    default:
      return "other";
  }
  switch (n) {
    case 1:
    case 2:
      return "few";
    default:
      return "many";
  }
}
"#,
    );
}

#[test]
fn boolean_return_wrapped() {
    example(
        "boolean-return-wrapped",
        r#"
function isBig(n: number) {
  if (n > 10) { // want "return the condition"
    return true;
  } else {
    return false;
  }
}
function isSmall(n: number) {
  if (n > 10) return false; // want "return the negated condition"
  return true;
}
function other(n: number) {
  if (n > 10) {
    return true;
  }
  return n > 5;
}
"#,
    );
}

#[test]
fn boolean_ternary() {
    example(
        "boolean-ternary",
        r#"
function flags(a: number, b: unknown) {
  const x = a > 1 ? true : false; // want "gives the truth of its condition"
  const y = b ? false : true; // want "gives the negated truth of its condition"
  const z = b ? true : true;
  return [x, y, z];
}
"#,
    );
    let text = "const a = x > 1 ? true : false;\nconst b = x ? true : false;\nconst c = x + y ? false : true;\nconst d = !x ? true : false;\n";
    let (out, applicabilities) = fixes::fixed("boolean-ternary", text);
    assert_eq!(out, "const a = x > 1;\nconst b = !!x;\nconst c = !(x + y);\nconst d = !x;\n");
    assert_eq!(applicabilities, [Safe, Safe, Safe, Safe]);
}

#[test]
fn negated_if_with_else() {
    example(
        "negated-if-with-else",
        r#"
function pick(ready: boolean, a: number, b: number) {
  if (!ready) { // want "swap the branches"
    return a;
  } else {
    return b;
  }
}
function chain(a: number, b: number) {
  if (a !== b) { // want "swap the branches"
    return 1;
  } else {
    return 2;
  }
}
function fine(ready: boolean, a: number) {
  if (!ready) {
    return a;
  }
  if (!ready) {
    return 1;
  } else if (a) {
    return 2;
  }
  return 0;
}
"#,
    );
}

#[test]
fn redundant_boolean_cast() {
    example(
        "redundant-boolean-cast",
        r#"
function test(value: unknown, items: unknown[]) {
  if (!!value) { // want "conversion to boolean is redundant"
    return 1;
  }
  while (Boolean(items.pop())) { // want "conversion to boolean is redundant"
    items.length;
  }
  const kept = !!value;
  const negated = !Boolean(value); // want "conversion to boolean is redundant"
  return kept ? 2 : negated;
}
function shadowed(Boolean: (x: unknown) => boolean, v: unknown) {
  if (Boolean(v)) {
    return 1;
  }
  return 0;
}
"#,
    );
    let text = "if (!!x) {}\nif (Boolean(a && b)) {}\nconst c = !Boolean(a && b);\nconst d = !!!x;\n";
    let (out, applicabilities) = fixes::fixed("redundant-boolean-cast", text);
    assert_eq!(out, "if (x) {}\nif (a && b) {}\nconst c = !(a && b);\nconst d = !x;\n");
    assert_eq!(applicabilities, [Safe, Safe, Safe, Safe]);
}

#[test]
fn return_of_fresh_variable() {
    example(
        "return-of-fresh-variable",
        r#"
function compute(a: number) {
  const result = a * 2;
  return result; // want "`result` is returned right after it is declared"
}
function fail(message: string) {
  const error = new Error(message);
  throw error; // want "`error` is thrown right after it is declared"
}
function typed(a: number) {
  const result: number = a * 2;
  return result;
}
function used(a: number) {
  const result = a * 2;
  console.log(result);
  return result;
}
"#,
    );
    let (out, applicabilities) =
        fixes::fixed("return-of-fresh-variable", "function f() {\n  const x = g();\n  return x;\n}\n");
    assert_eq!(out, "function f() {\n  return g();\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}

#[test]
fn label_on_non_loop() {
    example(
        "label-on-non-loop",
        r#"
function f(items: number[]) {
  http://example.com
  fetchIt(); // want "the label `http` marks a statement"
  outer: for (const a of items) {
    for (const b of items) {
      if (a === b) continue outer;
    }
  }
  block: {
    if (items.length) break block;
  }
}
declare function fetchIt(): void;
"#
        .replace("http://example.com\n  fetchIt(); // want", "http: fetchIt(); // want")
        .as_str(),
    );
}

#[test]
fn comma_sequence() {
    example(
        "comma-sequence",
        r#"
function f(a: number[], g: () => void) {
  for (let i = 0, j = 10; i < j; i++, j--) {
    a.push(i);
  }
  (0, g)();
  return a.pop(), a.length; // want "the comma operator joins these expressions"
}
"#,
    );
}

#[test]
fn bare_block() {
    example(
        "bare-block",
        r#"
function f(a: number[]) {
  { // want "this block groups statements without a reason"
    a.push(1);
  }
  {
    const x = 2;
    a.push(x);
  }
  switch (a.length) {
    case 1: {
      a.pop();
      break;
    }
  }
  return a;
}
"#,
    );
}

#[test]
fn pointless_final_jump() {
    example(
        "pointless-final-jump",
        r#"
function f(a: number[]) {
  for (const x of a) {
    if (x) {
      continue;
    }
    a.push(x);
    continue; // want "this `continue` is the last statement"
  }
  if (a.length) {
    return;
  }
  a.pop();
  return; // want "this `return` is the last statement"
}
function g(a: number) {
  return a;
}
"#,
    );
    let (out, applicabilities) =
        fixes::fixed("pointless-final-jump", "function f() {\n  g();\n  return;\n}\n");
    assert_eq!(out, "function f() {\n  g();\n  \n}\n");
    assert_eq!(applicabilities, [Safe]);
}

#[test]
fn useless_constructor() {
    example(
        "useless-constructor",
        r#"
class Base {
  constructor() {} // want "this constructor is empty"
}
class Documented extends Base {
  /** Takes a name. */
  constructor(name) {
    super(name);
  }
}
class Derived extends Base {
  constructor(...args) { // want "only passes its arguments to `super`"
    super(...args);
  }
}
class Narrowed extends Base {
  constructor(a: string) {
    super(a);
  }
}
class Kept extends Base {
  private constructor() {
    super();
  }
}
class Properties {
  constructor(private readonly a: number) {}
}
"#,
    );
    let (_, applicabilities) = fixes::fixed("useless-constructor", "class A {\n  constructor() {}\n}\n");
    assert_eq!(applicabilities, [Safe]);
}

#[test]
fn undefined_initializer() {
    example(
        "undefined-initializer",
        r#"
function f(undefinedValue: unknown) {
  let a = undefined; // want "starts as `undefined`"
  let b;
  var c = undefined;
  const d = undefined;
  return [a, b, c, d, undefinedValue];
}
function g(undefined: number) {
  let x = undefined;
  return x;
}
"#,
    );
    let (out, applicabilities) =
        fixes::fixed_in(Dialect::JAVASCRIPT, "undefined-initializer", "let a = undefined;\n");
    assert_eq!((out.as_str(), applicabilities), ("let a;\n", vec![Safe]));
    let (_, applicabilities) = fixes::fixed("undefined-initializer", "let a = undefined;\n");
    assert_eq!(applicabilities, [Unsafe]);
}
