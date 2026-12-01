mod common;

use common::example;

#[test]
fn file_used_after_with() {
    example(
        "file-used-after-with",
        r#"
import gzip


def load(path):
    with open(path) as f:
        header = f.readline()
    rows = f.read()  # want "`f` was closed at the end of the `with` statement, so the call raises `ValueError`"
    return header, rows


def lines(path):
    with gzip.open(path, "rt") as g:
        pass
    return [line for line in g]  # want "`g` was closed at the end of the `with` statement, so iterating over it raises `ValueError`"


def fine(path):
    with open(path) as f:
        data = f.read()
    print(f.name, f.closed)
    return data


def rebound(path):
    with open(path) as f:
        data = f.read()
    f = open(path)
    return data, f.read()


def other(path, opener):
    with opener(path) as f:
        pass
    return f.read()


def nested(path):
    with open(path) as f:
        pass

    def later():
        return f.read()

    return later
"#,
    );
}
