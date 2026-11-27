mod common;

use common::example;

#[test]
fn shift_range() {
    example(
        "shift-range",
        r#"
class Bits {
  long mask(int i, long l, byte b, Object o) {
    int a = i << 32; // want "shifting an `int` by 32 shifts it by 0"
    long c = l >>> 64; // want "shifting an `long` by 64 shifts it by 0"
    int d = b >> 40; // want "shifting an `int` by 40 shifts it by 8"
    long e = 1 << 40; // want "shifting an `int` by 40 shifts it by 8"
    i <<= -1; // want "shifting an `int` by -1 shifts it by 31"
    long f = 1L << 40;
    long g = l << 63;
    int h = i >>> 31;
    long k = ((Long) o) << 70; // want "shifting an `long` by 70 shifts it by 6"
    return a + c + d + e + f + g + h + k;
  }
}
"#,
    );
}

#[test]
fn shift_range_distances_in_every_radix() {
    example(
        "shift-range",
        r#"
class Radix {
  long mask(int i, long l) {
    int a = i << 0b100000; // want "shifting an `int` by 32 shifts it by 0"
    int b = i >> 040; // want "shifting an `int` by 32 shifts it by 0"
    long c = l << 0x40L; // want "shifting an `long` by 64 shifts it by 0"
    long d = l << 0xFFFFFFFFFFFFFFFFL; // want "shifting an `long` by -1 shifts it by 63"
    int e = i << 0xFFFFFFFF; // want "shifting an `int` by -1 shifts it by 31"
    long f = l << 9223372036854775807L; // want "shifting an `long` by 9223372036854775807 shifts it by 63"
    int g = i << 017;
    int h = i << 0;
    long k = l << 0_77L;
    return a + b + c + d + e + f + g + h + k;
  }
}
"#,
    );
}
