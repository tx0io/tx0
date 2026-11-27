mod common;

use common::example;

#[test]
fn primitive_array_as_list() {
    example(
        "primitive-array-as-list",
        r#"
import java.util.Arrays;
import java.util.List;

class Counts {
  void show(int[] counts, Integer[] boxed, int... more) {
    List<int[]> a = Arrays.asList(counts); // want "`Arrays.asList(counts)` holds the array as its only element"
    List<Integer> b = Arrays.asList(boxed);
    var c = List.of(more);
    long d = java.util.stream.Stream.of(counts).count();
  }
}
"#,
    );
}
