use crate::common::example;

#[test]
fn shell_command_built() {
    example(
        "shell-command-built",
        r#"
use std::process::Command;

fn run(dir: &str) {
    let a = Command::new("sh").arg("-c").arg(format!("ls {}", dir)).output(); // want "`sh` runs a command string built at run time"
    let b = Command::new("bash").args(["-c", dir]).status(); // want "`bash` runs a command string"
    let c = Command::new("sh").arg("-c").arg("ls /").output();
    let d = Command::new("ls").arg(dir).output();
}
"#,
    );
}
