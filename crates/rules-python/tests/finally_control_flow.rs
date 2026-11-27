mod common;

use common::example;

#[test]
fn finally_control_flow() {
    example(
        "finally-control-flow",
        r#"
def first(items, log):
    try:
        return items[0]
    finally:
        return None  # want "`return` in a `finally` block discards any exception in flight"


def loop(items, log):
    for item in items:
        try:
            log(item)
        finally:
            if item:
                break  # want "`break` in a `finally` block"
            continue  # want "`continue` in a `finally` block"


def fine(items, log):
    try:
        log(items)
    finally:
        for item in items:
            if item:
                break
            continue
        while items:
            break
        else:
            log(items)

        def callback():
            return 1

        log(callback)
    return items


def nested(items, log):
    for item in items:
        try:
            log(item)
        finally:
            for other in items:
                log(other)
            else:
                break  # want "`break` in a `finally` block"
            try:
                log(item)
            finally:
                return item  # want "`return` in a `finally` block"
"#,
    );
}
