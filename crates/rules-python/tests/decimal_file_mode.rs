mod common;
mod fixes;

use common::example;
use fixes::fixed;
use tx0_diagnostics::Applicability;

#[test]
fn fixes_write_octal() {
    let text = "import os\nos.chmod(p, 644)\nos.makedirs(p, mode=1777)\n";
    let expected = "import os\nos.chmod(p, 0o644)\nos.makedirs(p, mode=0o1777)\n";
    assert_eq!(fixed("decimal-file-mode", text), (expected.to_owned(), vec![Applicability::Safe; 2]));
}

#[test]
fn decimal_file_mode() {
    example(
        "decimal-file-mode",
        r#"
import os


def prepare(path):
    os.chmod(path, 644)  # want "`644` is a decimal number here; permissions are written `0o644`"
    os.makedirs(path, 755, exist_ok=True)  # want "`755` is a decimal number"
    os.mkdir(path, mode=700)  # want "`700` is a decimal number"
    os.umask(22)
    os.chmod(path, 0o644)
    os.chmod(path, 0)
    os.chmod(path, 384)
"#,
    );
}
