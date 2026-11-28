mod common;

use common::example;

#[test]
fn insecure_deserializer() {
    example(
        "insecure-deserializer",
        r#"
using System.IO;
using System.Runtime.Serialization.Formatters.Binary;

class Store
{
    object Load(Stream stream)
    {
        var formatter = new BinaryFormatter(); // want "`BinaryFormatter` can run code chosen by whoever controls the data"
        return formatter.Deserialize(stream);
    }
}
"#,
    );
}
