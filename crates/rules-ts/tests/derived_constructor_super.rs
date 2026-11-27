mod common;

use common::example;

#[test]
fn derived_constructor_super() {
    example(
        "derived-constructor-super",
        r#"
class Base {
  constructor(public id: number) {}
}
class Early extends Base {
  name: string;
  constructor(id: number) {
    this.name = "early"; // want "`this` is used before `super(...)` is called"
    super(id);
  }
}
class Missing extends Base {
  constructor(id: number) { // want "this constructor of a derived class never calls `super(...)`"
    console.log(id);
  }
}
class Orphan {
  constructor() {
    super(); // want "`super(...)` is called in a class that extends nothing"
  }
}
class Fine extends Base {
  constructor(id: number) {
    const later = () => this.id;
    super(id);
    later();
  }
}
"#,
    );
}
