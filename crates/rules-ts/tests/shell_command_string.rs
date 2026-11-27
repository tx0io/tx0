mod common;

use common::example;

#[test]
fn shell_command_string() {
    example(
        "shell-command-string",
        r#"
import { exec, execFile } from "child_process";
import * as cp from "node:child_process";
function run(branch: string) {
  exec("git log " + branch); // want "`exec` runs this command line, built from values, through a shell"
  cp.execSync(`git checkout ${branch}`); // want "`execSync` runs this command line"
  cp.spawn(`ls ${branch}`, { shell: true }); // want "`spawn` runs this command line"
  execFile("git", ["log", branch]);
  exec("git status");
}
"#,
    );
}
