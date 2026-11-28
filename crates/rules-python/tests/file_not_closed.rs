mod common;

use common::example;

#[test]
fn file_not_closed() {
    example(
        "file-not-closed",
        r#"
import json
from contextlib import closing


def load(path):
    data = open(path).read()  # want "this file is never closed: a method is called on it at once"
    config = json.load(open(path))
    with open(path) as handle:
        text = handle.read()
    with closing(open(path)) as other:
        rest = other.read()
    return data, config, text, rest
"#,
    );
}
