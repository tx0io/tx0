mod common;

use common::example;

#[test]
fn world_writable_file() {
    example(
        "world-writable-file",
        r#"
import java.io.File;
import java.nio.file.attribute.PosixFilePermissions;

class Perms {
  void set(File f) {
    PosixFilePermissions.fromString("rwxrwxrwx"); // want "`rwxrwxrwx` lets every user of the machine change the file"
    PosixFilePermissions.fromString("rw-r-----");
    f.setWritable(true, false); // want "`setWritable` with `ownerOnly` set to `false` applies to every user"
    f.setWritable(true, true);
  }
}
"#,
    );
}
