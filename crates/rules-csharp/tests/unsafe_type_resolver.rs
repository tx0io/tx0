mod common;

use common::example;

#[test]
fn unsafe_type_resolver() {
    example(
        "unsafe-type-resolver",
        r#"
using System.Web.Script.Serialization;

class Json
{
    object Read(string text)
    {
        var serializer = new JavaScriptSerializer(new SimpleTypeResolver()); // want "`SimpleTypeResolver` lets the JSON choose the types that are created"
        return serializer.DeserializeObject(text);
    }
}
"#,
    );
}
