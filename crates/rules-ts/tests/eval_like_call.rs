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
}
"#,
    );
}
