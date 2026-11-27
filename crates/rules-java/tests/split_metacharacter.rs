mod common;

use common::example;

#[test]
fn split_metacharacter() {
    example(
        "split-metacharacter",
        r#"
class Paths {
  String[] parts(String path, java.util.regex.Pattern pattern) {
    String[] a = path.split("."); // want "in which `.` matches every character"
    String[] b = path.split("|", 2); // want "in which `|` matches the empty string"
    String[] c = path.split("+"); // want "is not a valid regular expression"
    String[] d = path.split("\\.");
    String[] e = path.split("/");
    String[] f = pattern.split(".");
    return a.length > 0 ? a : b.length > 0 ? b : c.length > 0 ? c : d.length > 0 ? d : e.length > 0 ? e : f;
  }
}
"#,
    );
}

mod fixes;

#[test]
fn split_metacharacter_fixes() {
    use tx0_diagnostics::Applicability::Unsafe;
    let text = "class A {\n  Object f(String s) {\n    return s.split(\".\");\n  }\n}\n";
    let (out, applicabilities) = fixes::fixed("split-metacharacter", text);
    assert_eq!(out, "class A {\n  Object f(String s) {\n    return s.split(\"\\\\.\");\n  }\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}
