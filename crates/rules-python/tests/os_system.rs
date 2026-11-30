mod common;

use common::example;

#[test]
fn os_system() {
    example(
        "os-system",
        r#"
import os
import shlex


def run(name):
    os.system("rm -rf " + name)  # want "`os.system` runs a command built at run time through the shell"
    pipe = os.popen(name)  # want "`os.popen` runs"
    os.system("clear")
    os.system("kill -9 %d" % os.getpid())
    os.system("rm -rf " + shlex.quote(name))
    return pipe
"#,
    );
}
