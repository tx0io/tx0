use crate::common::example;

#[test]
fn exit_status_ignored() {
    example(
        "exit-status-ignored",
        r#"
use std::process::Command;

fn build(dir: &str) -> std::io::Result<()> {
    Command::new("make").current_dir(dir).status()?; // want "the exit status of `status` is thrown away"
    Command::new("strip").arg("out").output().unwrap(); // want "the exit status of `output` is thrown away"
    let mut child = Command::new("tar").arg("czf").spawn()?;
    child.wait()?;
    Ok(())
}

fn checked(dir: &str) -> std::io::Result<bool> {
    let status = Command::new("make").current_dir(dir).status()?;
    if !status.success() {
        return Ok(false);
    }
    let _ = Command::new("notify").status();
    Ok(Command::new("true").status()?.success())
}

fn killed() -> std::io::Result<()> {
    let mut child = Command::new("server").spawn()?;
    child.kill()?;
    child.wait()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn setup() {
        std::process::Command::new("git").arg("init").status().unwrap();
    }
}

fn other(task: &mut Task) -> std::io::Result<()> {
    task.status()?;
    task.wait()?;
    Ok(())
}
"#,
    );
}
