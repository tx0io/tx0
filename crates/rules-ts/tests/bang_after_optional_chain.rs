mod common;

use common::example;

#[test]
fn bang_after_optional_chain() {
    example(
        "bang-after-optional-chain",
        r#"
function read(user: { name?: string; profile?: { city: string } } | undefined) {
  const name = user?.name!; // want "this `!` contradicts the `?.` before it"
  const city = user?.profile!.city;
  const plain = user!.name;
  return [name, city, plain];
}
"#,
    );
}
