mod common;

use common::example;

#[test]
fn repeated_type_member() {
    example(
        "repeated-type-member",
        r#"
type Id = string | number | string; // want "`string` is already in this union"
type Named = { name: string };
type Both = Named & { id: number } & Named; // want "`Named` is already in this intersection"
type Fine = string | number;
"#,
    );
}
