mod common;

use common::example;

#[test]
fn os_system() {
    example(
        "os-system",
        r#"
import os


def run(name):
    os.system("rm -rf " + name)  # want "`os.system` runs a command built at run time through the shell"
    pipe = os.popen(name)  # want "`os.popen` runs"
    os.system("clear")
    return pipe
"#,
    );
}
