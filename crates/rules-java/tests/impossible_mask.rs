mod common;

use common::example;

#[test]
fn impossible_mask() {
    example(
        "impossible-mask",
        r#"
class Masks {
  boolean check(int flags) {
    boolean a = (flags & 0x4) == 0x8; // want "`(flags & 0x4) == 0x8` is always false"
    boolean b = (flags | 0x4) != 0x8; // want "`(flags | 0x4) != 0x8` is always true"
    boolean c = (flags & 0) == 0; // want "`(flags & 0) == 0` is always true"
    boolean d = (flags & 0xC) == 0x8;
    boolean e = (flags | 0x4) == 0xC;
    return a || b || c || d || e;
  }
}
"#,
    );
}
