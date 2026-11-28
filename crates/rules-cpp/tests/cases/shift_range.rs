use super::common;

use common::example;

#[test]
fn shift_range() {
    example(
        "shift-range",
        r#"
#include <stdint.h>

typedef unsigned long long u64_t;

long shifts(int i, unsigned char c, long l, uint64_t w, u64_t v, mystery_t m, __int128 big)
{
  long r = 0;
  r += 1 << 32; // want "`1` has 32 bits, so shifting it by 32 is undefined"
  r += i << 40; // want "`i` has 32 bits, so shifting it by 40 is undefined"
  r += c >> 32; // want "`c` has 32 bits, so shifting it by 32 is undefined"
  r += l << 64; // want "`l` has 64 bits, so shifting it by 64 is undefined"
  r += w >> 64; // want "`w` has 64 bits, so shifting it by 64 is undefined"
  r += v << 70; // want "`v` has 64 bits, so shifting it by 70 is undefined"
  r += i >> -1; // want "the shift count -1 is negative"
  r += m << -2; // want "the shift count -2 is negative"
  i <<= 33; // want "`i` has 32 bits, so shifting it by 33 is undefined"
  r += 1 << 31;
  r += 1UL << 40;
  r += 1ULL << 63;
  r += 0x100000000 << 8;
  r += c << 24;
  r += l << 40;
  r += w << 63;
  r += m << 40;
  r += big << 64;
  r += (long)i << 40;
  return r;
}
"#,
    );
}
