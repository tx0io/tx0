use crate::common::example;

#[test]
fn read_line_not_cleared() {
    example(
        "read-line-buffer-not-cleared",
        r#"
use std::io::BufRead;

fn commands(input: &mut impl BufRead) -> std::io::Result<()> {
    let mut line = String::new();
    loop {
        if input.read_line(&mut line)? == 0 { // want "`read_line` appends to `line`, which the loop never clears"
            break;
        }
        if line.trim() == "quit" {
            break;
        }
    }
    Ok(())
}

fn cleared(input: &mut impl BufRead) -> std::io::Result<()> {
    let mut line = String::new();
    while input.read_line(&mut line)? > 0 {
        handle(&line);
        line.clear();
    }
    Ok(())
}

fn inside(input: &mut impl BufRead) -> std::io::Result<()> {
    loop {
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            break;
        }
        handle(&line);
    }
    Ok(())
}

fn collects(input: &mut impl BufRead) -> std::io::Result<String> {
    let mut text = String::new();
    while !text.ends_with("\n\n") {
        if input.read_line(&mut text)? == 0 {
            break;
        }
    }
    Ok(text)
}

fn taken(input: &mut impl BufRead, out: &mut Vec<String>) -> std::io::Result<()> {
    let mut line = String::new();
    while input.read_line(&mut line)? > 0 {
        out.push(std::mem::take(&mut line));
    }
    Ok(())
}

fn headers(input: &mut impl BufRead) -> std::io::Result<String> {
    let mut head = String::new();
    loop {
        let start = head.len();
        input.read_line(&mut head)?;
        if &head[start..] == "\r\n" {
            break;
        }
    }
    Ok(head)
}

fn once(input: &mut impl BufRead) -> std::io::Result<String> {
    let mut line = String::new();
    input.read_line(&mut line)?;
    Ok(line)
}
"#,
    );
}
