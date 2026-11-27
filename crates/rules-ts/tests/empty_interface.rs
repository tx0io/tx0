mod common;

use common::example;

#[test]
fn empty_interface() {
    example(
        "empty-interface",
        r#"
interface Props {} // want "this interface declares no members"
interface Base {
  id: number;
}
interface Options extends Base {} // want "this interface declares no members"
interface Named {
  name: string;
}
interface Both extends Base, Named {}
"#,
    );
}
