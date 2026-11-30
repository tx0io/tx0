mod common;

use common::example;

#[test]
fn eval_like_call() {
    example(
        "eval-like-call",
        r#"
function run(code: string, name: string) {
  eval(code); // want "`eval` runs a string as code"
  const f = new Function("a", code); // want "`Function` builds a function from strings of code"
  setTimeout(`refresh("${name}")`, 100); // want "a timer given a string runs it as code"
  setTimeout(() => f(name), 100);
  // Code made only of literals and numbers: nothing from outside reaches it.
  const global = Function("return this")();
  const load = new Function("id", "return import(id)");
  eval("require");
  setTimeout("tick()", 10);
  const PREFIX = "return ";
  eval(PREFIX + 1);
  eval(PREFIX + code); // want "`eval` runs a string as code"
  return [global, load];
}
"#,
    );
}
