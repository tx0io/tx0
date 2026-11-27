mod common;

use common::example;

#[test]
fn constant_overflow() {
    example(
        "constant-overflow",
        r#"
class Durations {
  static final long YEAR = 1000 * 60 * 60 * 24 * 365; // want "`1000 * 60 * 60 * 24 * 365` overflows `int`"
  static final long YEAR_LONG = 1000L * 60 * 60 * 24 * 365;
  static final long DAY = 1000 * 60 * 60 * 24;
  static final int HASH = 0x9E3779B9 * 31;
  static final double BIG = 65536 * 65536; // want "`65536 * 65536` overflows `int`"

  long nanos(long start) {
    long a = start + 3_000_000 * 1_000; // want "`3_000_000 * 1_000` overflows `int`"
    long b = (long) (2_000_000_000 + 2_000_000_000); // want "overflows `int`"
    String c = "" + 65536 * 65536;
    return a + b + c.length();
  }

  long year() {
    return 365 * 24 * 60 * 60 * 1000; // want "overflows `int`"
  }
}
"#,
    );
}

mod fixes;

#[test]
fn constant_overflow_fixes() {
    use tx0_diagnostics::Applicability::Unsafe;
    let text = "class A {\n  long a = 1000 * 60 * 60 * 24 * 365;\n}\n";
    let (out, applicabilities) = fixes::fixed("constant-overflow", text);
    assert_eq!(out, "class A {\n  long a = 1000L * 60 * 60 * 24 * 365;\n}\n");
    assert_eq!(applicabilities, [Unsafe]);
}
