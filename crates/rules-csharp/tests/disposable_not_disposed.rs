mod common;

use common::example;

#[test]
fn disposable_not_disposed() {
    example(
        "disposable-not-disposed",
        r#"
using System.IO;

class Files
{
    string Read(string path)
    {
        var reader = new StreamReader(path); // want "the `StreamReader` in `reader` is never disposed"
        var text = reader.ReadToEnd();
        using var other = new StreamReader(path);
        var kept = new FileStream(path, FileMode.Open);
        Store(kept);
        var closed = new StreamWriter(path);
        closed.Write(text);
        closed.Dispose();
        return text + other.ReadToEnd();
    }

    void Store(Stream s) { }
}
"#,
    );
}
