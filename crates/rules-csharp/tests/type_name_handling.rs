mod common;

use common::example;

#[test]
fn type_name_handling() {
    example(
        "type-name-handling",
        r#"
using Newtonsoft.Json;

class Settings
{
    JsonSerializerSettings Make() => new JsonSerializerSettings
    {
        TypeNameHandling = TypeNameHandling.All, // want "`TypeNameHandling.All` lets the JSON choose the types that are created"
    };

    JsonSerializerSettings Safe() => new JsonSerializerSettings { TypeNameHandling = TypeNameHandling.None };
}
"#,
    );
}
