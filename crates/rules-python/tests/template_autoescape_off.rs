mod common;

use common::example;

#[test]
fn template_autoescape_off() {
    example(
        "template-autoescape-off",
        r#"
import jinja2
from jinja2 import Environment, select_autoescape


def environments(loader, options):
    a = jinja2.Environment(loader=loader)  # want "this Jinja environment does not escape values, since `autoescape` is not given"
    b = Environment(loader=loader, autoescape=False)  # want "this Jinja environment is told not to escape values"
    c = Environment(loader=loader, autoescape=True)
    d = Environment(autoescape=select_autoescape())
    e = Environment(**options)
    return a, b, c, d, e
"#,
    );
}
