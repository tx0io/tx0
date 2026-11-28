mod common;

use common::example;

#[test]
fn format_call_mismatch() {
    example(
        "format-call-mismatch",
        r#"
def messages(a, b, args, kwargs):
    return [
        "{} and {}".format(a),  # want "the template has 2 `{}` fields, but 1 positional values are given"
        "{0} {2}".format(a, b),  # want "the field `{2}` has no value; 2 positional values are given"
        "{name}".format(nmae=a),  # want "the field `{name}` has no keyword argument of that name"
        "{} {0}".format(a, b),  # want "the template mixes `{}` with numbered fields"
        "{".format(a),  # want "`str.format` refuses this template: a `{` is never closed"
        "{} {}".format(*args),
        "{x}".format(**kwargs),
        "{{}} {}".format(a),
        "{a.real:>{width}}".format(a=a, width=b),
        "{}".format(a, b),
    ]
"#,
    );
}
