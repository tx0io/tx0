use crate::common::example;

#[test]
fn partial_read_write_ignored() {
    example(
        "partial-read-write-ignored",
        r#"
fn f(file: &mut std::fs::File, buf: &[u8], out: &mut [u8]) -> std::io::Result<()> {
    file.write(buf)?; // want "the number of bytes `write` handled is dropped"
    file.read(&mut out[..]).unwrap(); // want "the number of bytes `read` handled is dropped"
    file.write_all(buf)?;
    let n = file.read(out)?;
    let _guard = lock.read();
    Ok(())
}
"#,
    );
}
