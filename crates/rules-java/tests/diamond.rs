mod common;

use common::example;

#[test]
fn diamond() {
    example(
        "diamond",
        r#"
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

class Registry {
  private final Map<String, List<Integer>> index = new HashMap<String, List<Integer>>(); // want "the type arguments `<String, List<Integer>>` can be inferred"

  void fill() {
    List<String> names = new ArrayList<String>(); // want "the type arguments `<String>` can be inferred"
    List<String> copy = new ArrayList<>(names);
    List<? extends Number> numbers = new ArrayList<Integer>();
    Runnable r = new Runnable() {
      public void run() {}
    };
    var all = new ArrayList<String>();
  }
}
"#,
    );
}

mod fixes;

#[test]
fn diamond_fixes() {
    use tx0_diagnostics::Applicability::Unsafe;
    let text = "class A {\n  java.util.List<String> a = new java.util.ArrayList<String>();\n}\n";
    let (out, applicabilities) = fixes::fixed("diamond", text);
    assert_eq!(out, "class A {\n  java.util.List<String> a = new java.util.ArrayList<>();\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}
