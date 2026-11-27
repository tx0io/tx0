mod common;

use common::example;

#[test]
fn int_bits_to_double() {
    example(
        "int-bits-to-double",
        r#"
class Bits {
  double decode(int raw, long wide) {
    double a = Double.longBitsToDouble(raw); // want "`raw` has only 32 bits"
    double b = Double.longBitsToDouble(wide);
    return a + b;
  }
}
"#,
    );
}
