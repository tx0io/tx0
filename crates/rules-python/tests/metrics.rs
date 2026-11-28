mod common;

use std::fmt::Write as _;

use common::example;

#[test]
fn nesting_weighted_complexity() {
    example(
        "nesting-weighted-complexity",
        r#"
def tangled(rows, log):  # want "`tangled` has a nesting-weighted complexity of 26, more than 25"
    for row in rows:
        if row:
            for cell in row:
                if cell and cell.ok:
                    while cell.next:
                        if cell.x:
                            log(cell)
                        elif cell.y:
                            log(1)
                        else:
                            log(2)
        elif row is None:
            log(0)
        else:
            log(3)


def flat(rows, log):
    if rows:
        log(1)
    if rows and log:
        log(2)
    for row in rows:
        log(row)
    while rows:
        rows = rows[1:]
"#,
    );
}

#[test]
fn complex_class() {
    let mut text = String::from(
        "class Big:  # want \"the methods of `Big` have a total complexity of 81, more than 80\"\n",
    );
    for i in 0..27 {
        let _ = writeln!(
            text,
            "    def m{i}(self, a, b):\n        if a:\n            return 1\n        return b or a\n"
        );
    }
    text.push_str("\n\nclass Small:\n    def m(self, a):\n        if a:\n            return 1\n");
    example("complex-class", &text);
}

#[test]
fn long_line() {
    let wide = format!("print({})", "x+".repeat(60) + "x");
    let text = format!(
        "def f(x):\n    {wide}  # want \"characters wide, more than 120\"\n    print(x)\n\n\n# https://example.com/{}\n",
        "a".repeat(120)
    );
    example("long-line", &text);
}

#[test]
fn too_many_locals() {
    let mut text =
        String::from("def busy(p1, p2, p3, p4):  # want \"`busy` binds 16 local variables, more than 15\"\n");
    for i in 0..15 {
        let _ = writeln!(text, "    v{i} = p1");
    }
    text.push_str("    for item in p2:\n        pass\n\n\ndef calm(p1, p2):\n    a = p1\n    return a\n");
    example("too-many-locals", &text);
}

#[test]
fn fstring_in_fstring() {
    example(
        "fstring-in-fstring",
        r#"
def show(name, items, width):
    print(f"{name}: {', '.join(f'<{i}>' for i in items)}")  # want "this f-string is nested in a replacement field"
    print(f"{name:>{width}}")
    print(f"{name!r}")
"#,
    );
}

#[test]
fn too_many_fields() {
    let mut text = String::from(
        "class Wide:  # want \"`Wide` has 16 instance attributes, more than 15\"\n    def __init__(self):\n",
    );
    for i in 0..15 {
        let _ = writeln!(text, "        self.a{i} = {i}");
    }
    text.push_str("\n    def reset(this):\n        this.extra = 0\n        this.a1 = 1\n        other.b = 2\n\n\nclass Narrow:\n    def __init__(self):\n        self.a = 1\n");
    example("too-many-fields", &text);
}
