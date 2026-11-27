mod common;

use common::example;

#[test]
fn record_array_component() {
    example(
        "record-array-component",
        r#"
record Packet(String name, byte[] payload) {} // want "the array `payload` is compared by identity"

record Point(int x, int y) {}

record Safe(int[] values) {
  @Override
  public boolean equals(Object o) {
    return o instanceof Safe s && java.util.Arrays.equals(values, s.values);
  }

  @Override
  public int hashCode() {
    return java.util.Arrays.hashCode(values);
  }
}
"#,
    );
}
