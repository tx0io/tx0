mod common;

use common::example;

#[test]
fn subprocess_shell() {
    example(
        "subprocess-shell",
        r#"
import shlex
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


ROOT = "/srv"
JOBS = 4


def fixed(name, count, verbose):
    # Built only from literals, numbers and quoted values: nothing from outside can change it.
    subprocess.run(f"make -j{JOBS} -C {ROOT}", shell=True)
    subprocess.run("sleep %d" % count, shell=True)
    subprocess.run("ls " + shlex.quote(name), shell=True)
    subprocess.run(f"git log -n {int(count)}", shell=True)
    subprocess.run("ls " + ("-l" if verbose else "-1"), shell=True)
    subprocess.run(" ".join(["ls", "-l", ROOT]), shell=True)
    # A part that is not fixed makes the whole command built at run time.
    subprocess.run(f"make -C {ROOT} {name}", shell=True)  # want "`subprocess.run` runs"
    subprocess.run("ls " + ("-l" if verbose else name), shell=True)  # want "`subprocess.run` runs"
    subprocess.run("echo %s" % name, shell=True)  # want "`subprocess.run` runs"
    subprocess.run(" ".join(["ls", name]), shell=True)  # want "`subprocess.run` runs"
"#,
    );
}
