mod common;

use common::example;

#[test]
fn method_named_like_class() {
    example(
        "method-named-like-class",
        r#"
class Account {
  private int balance;

  public void Account() { // want "`Account` is a method, not a constructor"
    balance = 10;
  }

  public static Account Account(int b) {
    return new Account();
  }
}
"#,
    );
}
