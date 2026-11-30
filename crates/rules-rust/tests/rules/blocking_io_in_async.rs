use crate::common::example;

#[test]
fn blocking_io_in_async() {
    example(
        "blocking-io-in-async",
        r#"
use std::fs::{self, File};
use std::process::Command;

async fn load(path: &str) -> std::io::Result<String> {
    let text = fs::read_to_string(path)?; // want "`fs::read_to_string` blocks the executor's thread"
    let file = File::open(path)?; // want "`File::open` blocks the executor's thread"
    let out = Command::new("git").arg("status").output()?; // want "`Command::output` blocks the executor's thread"
    Ok(text)
}

async fn offloaded(path: String) -> std::io::Result<String> {
    tokio::task::spawn_blocking(move || std::fs::read_to_string(path)).await?
}

fn sync(path: &str) -> std::io::Result<String> {
    fs::read_to_string(path)
}

async fn main() {
    let config = fs::read_to_string("config.toml").unwrap();
}

fn spawns(path: String) {
    let task = async move {
        fs::write(&path, b"x").unwrap(); // want "`fs::write` blocks the executor's thread"
    };
}

#[tokio::test]
async fn reads_fixture() {
    let text = fs::read_to_string("fixture.txt").unwrap();
}
"#,
    );
}

#[test]
fn async_file_system_in_the_file() {
    example(
        "blocking-io-in-async",
        r#"
use tokio::fs;

async fn load(path: &str) -> std::io::Result<String> {
    let text = fs::read_to_string(path).await?;
    let raw = std::fs::read(path)?; // want "`std::fs::read` blocks the executor's thread"
    Ok(text)
}
"#,
    );
}
