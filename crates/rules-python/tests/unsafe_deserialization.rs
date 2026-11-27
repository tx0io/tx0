mod common;

use common::example;

#[test]
fn unsafe_deserialization() {
    example(
        "unsafe-deserialization",
        r#"
import pickle
import marshal as m
from pickle import loads
import json


def read(data, path):
    a = pickle.loads(data)  # want "`pickle.loads` can run code that the data names"
    b = loads(data)  # want "`pickle.loads`"
    c = m.loads(data)  # want "`marshal.loads`"
    with open(path, "rb") as f:
        d = pickle.Unpickler(f).load()  # want "`pickle.Unpickler`"
    return a, b, c, d, json.loads(data), pickle.dumps(data)
"#,
    );
}
