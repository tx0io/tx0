mod common;

use common::example;

#[test]
fn too_many_parameters() {
    example(
        "too-many-parameters",
        r#"
def connect(host, port, user, password, timeout, retries, verbose, proxy):  # want "`connect` takes 8 parameters, more than the limit of 7"
    return host


class Client:
    def open(self, host, port, user, password, timeout, retries, verbose):
        return self

    def send(self, a, b, c, d, e, f, g, *, h):  # want "`send` takes 8 parameters"
        return self


def flexible(a, b, c, *args, **kwargs):
    return args
"#,
    );
}
