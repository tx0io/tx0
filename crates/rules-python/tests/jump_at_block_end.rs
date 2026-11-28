mod common;

use common::example;

#[test]
fn jump_at_block_end() {
    example(
        "jump-at-block-end",
        r#"
def save(x):
    x.write()
    return  # want "this jump does nothing: the function ends here anyway"


def stub():
    return


def loop(items):
    for item in items:
        item.go()
        continue  # want "this jump does nothing: the next pass starts here anyway"
    while items:
        continue
"#,
    );
}
