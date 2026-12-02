use super::common;

use common::example;

#[test]
fn lowercase_long_suffix() {
    example(
        "lowercase-long-suffix",
        r#"
#define BIG 100l // want "the suffix of `100l` is easily read as a digit"

long values(void)
{
  long a = 10l; // want "the suffix of `10l` is easily read as a digit"
  unsigned long b = 0xfful; // want "the suffix of `0xfful` is easily read as a digit"
  long double c = 1.5l; // want "the suffix of `1.5l` is easily read as a digit"
  long long d = 7ll; // want "the suffix of `7ll` is easily read as a digit"
  long e = 10L;
  unsigned f = 0xfu;
  float g = 1.0f;
  return a + b + (long)c + d + e + f + (long)g + BIG;
}
"#,
    );
}

use super::fixes;

#[test]
fn lowercase_long_suffix_fix() {
    use tx0_diagnostics::Applicability::Unsafe;
    let text = "long a = 10l;\nunsigned long long b = 1ull;\n";
    let (out, applicabilities) = fixes::fixed("lowercase-long-suffix", text);
    assert_eq!(out, "long a = 10L;\nunsigned long long b = 1uLL;\n");
    assert_eq!(applicabilities, [Unsafe, Unsafe]);
}
