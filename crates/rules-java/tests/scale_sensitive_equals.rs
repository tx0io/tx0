mod common;

use common::example;

#[test]
fn scale_sensitive_equals() {
    example(
        "scale-sensitive-equals",
        r#"
import java.math.BigDecimal;

class Totals {
  boolean matches(BigDecimal price, BigDecimal limit) {
    boolean r = price.equals(limit); // want "`price.equals(...)` also compares the scale"
    return r || price.compareTo(limit) == 0;
  }
}
"#,
    );
}
