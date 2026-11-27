mod common;

use common::example;

#[test]
fn eval_exec() {
    example(
        "eval-exec",
        r#"
import builtins


def run(expression, code, eval_):
    value = eval(expression)  # want "`eval` runs code built at run time"
    exec(code, {})  # want "`exec` runs code built at run time"
    exec("x = 1")
    eval("1 + 2")
    return value, eval_(expression), builtins


class Shell:
    def eval(self, text):
        return self.eval(text)
"#,
    );
}
