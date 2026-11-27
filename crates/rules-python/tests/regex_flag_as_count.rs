mod common;

use common::example;

#[test]
fn regex_flag_as_count() {
    example(
        "regex-flag-as-count",
        r#"
import re


def clean(text):
    a = re.sub(r"\s+", " ", text, re.IGNORECASE)  # want "`re.IGNORECASE` is taken as `count` here, not as a flag"
    b = re.split(r",", text, re.M)  # want "`re.M` is taken as `maxsplit` here"
    c = re.sub(r"\s+", " ", text, flags=re.I)
    d = re.sub(r"\s+", " ", text, 1)
    return a, b, c, d
"#,
    );
}
