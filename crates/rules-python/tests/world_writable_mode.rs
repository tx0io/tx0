mod common;

use common::example;

#[test]
fn world_writable_mode() {
    example(
        "world-writable-mode",
        r#"
import os
import stat


def share(path):
    os.chmod(path, 0o777)  # want "`os.chmod` lets every user write the file"
    os.chmod(path, stat.S_IRWXU | stat.S_IWOTH)  # want "`os.chmod` lets every user write"
    os.chmod(path, 0o755)
    os.chmod(path, stat.S_IRUSR | stat.S_IWUSR)
"#,
    );
}
