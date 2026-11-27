mod common;

use common::example;

#[test]
fn duplicate_factory_element() {
    example(
        "duplicate-factory-element",
        r#"
import java.util.Map;
import java.util.Set;

class Tables {
  Set<String> a = Set.of("x", "y", "x"); // want "`"x"` appears twice"
  Map<String, Integer> b = Map.of("k", 1, "k", 2); // want "`"k"` appears twice"
  Map<String, Integer> c = Map.of("k", 1, "j", 1);
  Set<Integer> d = Set.of(1, 2, 3);
}
"#,
    );
}
