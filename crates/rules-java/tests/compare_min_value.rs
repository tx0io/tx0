mod common;

use common::example;

#[test]
fn compare_min_value() {
    example(
        "compare-min-value",
        r#"
class Version implements Comparable<Version> {
  int major;

  @Override
  public int compareTo(Version other) {
    if (other == null) {
      return Integer.MIN_VALUE; // want "`Integer.MIN_VALUE` stays negative when a caller negates it"
    }
    return Integer.compare(major, other.major);
  }

  int lowest() {
    return Integer.MIN_VALUE;
  }
}
"#,
    );
}
