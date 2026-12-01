mod common;

use common::example;

#[test]
fn nan_check() {
    example(
        "nan-check",
        r#"
class Numbers {
  boolean invalid(double d, float f, Double boxed, int i) {
    boolean r = d != d; // want "`d != d` tests whether `d` is NaN"
    r = f == f; // want "`f == f` tests that `f` is not NaN"
    r = boxed != boxed;
    r = i != i;
    return r;
  }
}
"#,
    );
}

mod fixes;

#[test]
fn nan_check_fixes() {
    use tx0_diagnostics::Applicability::Unsafe;
    let text = "class A {\n  boolean f(double d, float g) {\n    return d != d || g == g;\n  }\n}\n";
    let (out, applicabilities) = fixes::fixed("nan-check", text);
    assert_eq!(
        out,
        "class A {\n  boolean f(double d, float g) {\n    return Double.isNaN(d) || !Float.isNaN(g);\n  }\n}\n"
    );
    assert_eq!(applicabilities, [Unsafe, Unsafe]);
}
