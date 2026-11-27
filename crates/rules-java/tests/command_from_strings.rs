mod common;

use common::example;

#[test]
fn command_from_strings() {
    example(
        "command-from-strings",
        r#"
import java.io.IOException;

class Thumbnails {
  void make(String name) throws IOException {
    Runtime.getRuntime().exec("convert " + name + " thumb.png"); // want "the command is put together from strings at run time"
    String command = String.format("rm %s", name);
    Runtime.getRuntime().exec(command); // want "the command is put together"
    Runtime.getRuntime().exec(new String[] {"convert", name, "thumb.png"});
    new ProcessBuilder("sh", "-c", "ls " + name); // want "the command is put together"
    new ProcessBuilder("ls", name);
    Runtime.getRuntime().exec("ls " + "-l");
  }
}
"#,
    );
}
