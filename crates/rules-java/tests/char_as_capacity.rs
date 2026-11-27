mod common;

use common::example;

#[test]
fn char_as_capacity() {
    example(
        "char-as-capacity",
        r#"
class Json {
  String list(java.util.List<String> items) {
    StringBuilder sb = new StringBuilder('['); // want "`'['` is taken as the initial capacity"
    StringBuilder ok = new StringBuilder("[");
    StringBuilder sized = new StringBuilder(16);
    StringBuffer old = new StringBuffer('x'); // want "`'x'` is taken as the initial capacity"
    return sb.toString() + ok + sized + old;
  }
}
"#,
    );
}

mod fixes;

#[test]
fn char_as_capacity_fixes() {
    use tx0_diagnostics::Applicability::Unsafe;
    let text = "class A {\n  Object a = new StringBuilder('[');\n}\n";
    let (out, applicabilities) = fixes::fixed("char-as-capacity", text);
    assert_eq!(out, "class A {\n  Object a = new StringBuilder(\"[\");\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}
