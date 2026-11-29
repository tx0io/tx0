mod common;

use common::example;

#[test]
fn format_arguments() {
    example(
        "format-arguments",
        r#"
def messages(a, b, values, mapping):
    return [
        "%s and %s" % (a,),  # want "the format needs 2 values, but 1 is given"
        "%s" % (a, b),  # want "the format needs 1 value, but 2 are given"
        "%d%%" % (a, b),  # want "the format needs 1 value, but 2 are given"
        "%*d" % (a,),  # want "the format needs 2 values, but 1 is given"
        "done" % (a,),  # want "the format has no conversions, but 1 is given"
        "%s %s" % a.name,
        "%s %s" % 5,  # want "the format needs 2 values, but 1 is given"
        "%s %s" % {"a": 1},  # want "the format needs 2 values, but 1 dict is given"
        "%(a)s" % (a,),  # want "the format names its values, so it needs a mapping"
        "%(a)s %(b)s" % {"a": 1},  # want "the format uses the key `b`, which the dict does not have"
        "%q" % a,  # want "the format has a conversion `%q` that Python does not know"
        "50%" % a,  # want "the format ends with a single `%`"
        b"%b" % (a,),
        "%b" % (a,),  # want "conversion `%b`"
        "%s and %s" % (a, b),
        "%s" % (a),
        "%s %s" % values,
        "%s %s" % (*values,),
        "%(a)s" % mapping,
        "%(a)s %(b)s" % {"a": 1, "b": 2, "c": 3},
        "%(a)s" % {"a": 1, **mapping},
        "%s" % {"a": 1},
        "%s %(a)s" % {"a": 1},
        "done" % {"a": 1},
        f"{a} %s" % (b,),
        "%-5.2f %#x %+d %ld" % (a, b, a, b),
    ]
"#,
    );
}
