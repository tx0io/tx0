mod common;

use common::example;

#[test]
fn useless_reraise() {
    example(
        "useless-reraise",
        r#"
def load(path):
    try:
        return open(path).read()
    except OSError:  # want "this handler raises what it caught unchanged, which is the same as not catching it"
        raise


def parse(text):
    try:
        return int(text)
    except ValueError as exc:  # want "this handler raises what it caught unchanged"
        raise exc


def guarded(text):
    try:
        return int(text)
    except ValueError:
        raise
    except Exception:
        return None
"#,
    );
}
