mod common;

use common::example;

#[test]
fn long_parameter_list() {
    example(
        "long-parameter-list",
        r#"package p

func open(name string, flag, perm, size, mode, owner, group, retries int) error { return nil } // want "`open` takes 8 parameters, more than 7"

func fine(a, b, c, d, e, f, g int) {}

func unnamed(int, int, int, int, int, int, int, string) {} // want "`unnamed` takes 8 parameters, more than 7"
"#,
    );
}
