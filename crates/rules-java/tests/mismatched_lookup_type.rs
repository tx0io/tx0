mod common;

use common::example;

#[test]
fn mismatched_lookup_type() {
    example(
        "mismatched-lookup-type",
        r#"
import java.util.List;
import java.util.Map;
import java.util.Set;

class Lookups {
  boolean find(List<Long> ids, int id, Map<String, Integer> counts, Set<String> names, long wide) {
    boolean a = ids.contains(id); // want "`id` can never equal an element of type `Long`"
    boolean b = ids.contains(wide);
    Integer c = counts.get(42); // want "`42` can never equal an element of type `String`"
    boolean d = names.contains("x");
    ids.remove(0);
    return a || b || d;
  }
}
"#,
    );
}
