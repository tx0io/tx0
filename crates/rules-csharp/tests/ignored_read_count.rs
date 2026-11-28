mod common;

use common::example;

#[test]
fn ignored_read_count() {
    example(
        "ignored-read-count",
        r#"
using System.IO;
using System.Threading.Tasks;

class Reader
{
    async Task Load(Stream stream, byte[] buffer)
    {
        stream.Read(buffer, 0, buffer.Length); // want "the count that `Read` returns is ignored; it may read less than asked for"
        await stream.ReadAsync(buffer, 0, 16).ConfigureAwait(false); // want "the count that `ReadAsync` returns is ignored; it may read less than asked for"
        var n = stream.Read(buffer, 0, buffer.Length);
        stream.ReadExactly(buffer, 0, 4);
    }
}
"#,
    );
}
