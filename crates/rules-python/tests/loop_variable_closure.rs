mod common;

use common::example;

#[test]
fn loop_variable_closure() {
    example(
        "loop-variable-closure",
        r#"
def build(names, run, table):
    handlers = []
    for name in names:
        handlers.append(lambda: run(name))  # want "the lambda reads `name` when it is called, so it sees the value of the last pass"
        table[name] = lambda: run(name)  # want "the lambda reads `name` when it is called"
        handlers.append(lambda name=name: run(name))
        ordered = sorted(names, key=lambda other: other == name)
        run(ordered)
    return handlers
"#,
    );
}
