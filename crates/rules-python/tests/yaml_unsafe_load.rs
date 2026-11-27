mod common;

use common::example;

#[test]
fn yaml_unsafe_load() {
    example(
        "yaml-unsafe-load",
        r#"
import yaml
from yaml import load, SafeLoader


def read(text, loader):
    a = yaml.load(text)  # want "`yaml.load` without a safe loader can build any object"
    b = yaml.load(text, Loader=yaml.Loader)  # want "`yaml.load` with `Loader` builds any object"
    c = yaml.unsafe_load(text)  # want "`yaml.unsafe_load` builds any object"
    d = load(text, yaml.UnsafeLoader)  # want "with `UnsafeLoader`"
    e = yaml.load(text, Loader=SafeLoader)
    f = yaml.safe_load(text)
    g = yaml.load(text, Loader=loader)
    return a, b, c, d, e, f, g
"#,
    );
}
