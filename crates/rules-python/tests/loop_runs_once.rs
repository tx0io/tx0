mod common;

use common::example;

#[test]
fn loop_runs_once() {
    example(
        "loop-runs-once",
        r#"
def first_ready(queue, items):
    while queue:
        job = queue.pop()
        break  # want "this ends every pass of the `while` loop, so it runs at most once"
    for item in items:
        print(item)
        break
    for item in items:
        if item:
            continue
        break
    while True:
        try:
            return queue.get()
        except IndexError:
            continue
    for item in items:
        return item
    for item in items:
        break
    else:
        return None
"#,
    );
}
