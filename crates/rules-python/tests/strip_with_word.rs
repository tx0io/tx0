mod common;

use common::example;

#[test]
fn strip_with_word() {
    example(
        "strip-with-word",
        r#"
def clean(name, path, url, line, n):
    a = name.lstrip("PREFIX_")  # want "not the string itself"
    b = path.rstrip(".txt")  # want "`rstrip` removes any of the characters"
    c = url.lstrip("http://")  # want "`lstrip` removes any of the characters"
    d = line.strip(" \t\n")
    e = path.rstrip("/")
    f = n.lstrip("0")
    g = n.strip("0123456789")
    h = line.strip("abcdefghijklmnopqrstuvwxyz")
    i = name.removeprefix("PREFIX_")
    j = line.strip()
    k = name.lstrip(prefix)
    m = line.rstrip("ipz")
    o = size.rstrip("Gi G")
    p = path.lstrip("/media")  # want "not the string itself"
    return a, b, c, d, e, f, g, h, i, j, k, m, o, p
"#,
    );
}
