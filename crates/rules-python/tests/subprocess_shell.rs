mod common;

use common::example;

#[test]
fn subprocess_shell() {
    example(
        "subprocess-shell",
        r#"
import subprocess
from subprocess import Popen


def run(name, flag):
    subprocess.run("ls " + name, shell=True)  # want "`subprocess.run` runs a command built at run time through the shell"
    Popen(f"grep {name}", shell=True)  # want "`subprocess.Popen` runs"
    subprocess.getoutput(name)  # want "`subprocess.getoutput` runs"
    subprocess.run("ls -l", shell=True)
    subprocess.run(["ls", name])
    subprocess.run(name, shell=flag)
    subprocess.call(name, shell=False)
"#,
    );
}
