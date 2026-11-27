mod common;

use common::example;

#[test]
fn accessor_recursion() {
    example(
        "accessor-recursion",
        r#"
export class User {
  private _name = "";
  get name(): string {
    return this.name; // want "this getter reads `name` itself"
  }
  set name(v: string) {
    this.name = v; // want "this setter writes `name` itself"
  }
  get label(): string {
    return this._name;
  }
  set label(v: string) {
    this._name = v;
  }
}
"#,
    );
}
