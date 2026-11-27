mod common;

use common::example;

#[test]
fn unreachable_code() {
    example(
        "unreachable-code",
        r#"
def first(items, log):
    for item in items:
        if item:
            break
            log(item)  # want "this code is never reached"
        continue
        log("next")  # want "this code is never reached"
    return items
    log("done")  # want "this code is never reached"
    log("again")


def fail(message):
    raise ValueError(message)
    return None  # want "this code is never reached"


def empty():
    return
    yield


def guarded(items):
    if items:
        return items
    return []
"#,
    );
}
