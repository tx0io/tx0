mod common;

use common::example;

#[test]
fn command_string_without_shell() {
    example(
        "command-string-without-shell",
        r#"
import subprocess


def run(name):
    subprocess.run("git status")  # want "`subprocess.run` takes this whole string as the name of the program to run"
    subprocess.check_output("ls -l", shell=False)  # want "`subprocess.check_output` takes this whole string"
    subprocess.run("git status", shell=True)
    subprocess.run(["git", "status"])
    subprocess.run("ls")
    subprocess.run(name)
"#,
    );
}
