mod common;

use common::example;

#[test]
fn command_from_strings() {
    example(
        "command-from-strings",
        r#"
using System.Diagnostics;

class Shell
{
    void Delete(string path)
    {
        Process.Start("cmd.exe", "/c del " + path); // want "the command line is built from strings"
        Process.Start("notepad.exe", "readme.txt");
    }
}
"#,
    );
}
