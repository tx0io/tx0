mod common;

use common::example;

#[test]
fn notify_one() {
    example(
        "notify-one",
        r#"
class Gate {
  synchronized void open() {
    notify(); // want "`notify()` wakes only one of the waiting threads"
    notifyAll();
  }
}
"#,
    );
}

mod fixes;

#[test]
fn notify_one_fixes() {
    use tx0_diagnostics::Applicability::Unsafe;
    let text = "class A {\n  synchronized void f() {\n    this.notify();\n  }\n}\n";
    let (out, applicabilities) = fixes::fixed("notify-one", text);
    assert_eq!(out, "class A {\n  synchronized void f() {\n    this.notifyAll();\n  }\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}
