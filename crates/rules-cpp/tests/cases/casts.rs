//! casts

use super::common;

use common::example;

#[test]
fn reinterpret_cast() {
    example(
        "reinterpret-cast",
        r#"
#include <cstdint>

std::uintptr_t address(int *p) {
  return reinterpret_cast<std::uintptr_t>(p); // want "reinterpreted with `reinterpret_cast`"
}

int whole(double d) { return static_cast<int>(d); }
"#,
    );
}

#[test]
fn const_cast() {
    example(
        "const-cast",
        r#"
void fill(char *buffer);

void call(const char *text) {
  fill(const_cast<char *>(text)); // want "`const` is cast away"
}
"#,
    );
}

#[test]
fn c_style_cast() {
    example(
        "c-style-cast",
        r#"
int whole(double d, int *p) {
  (void)p;
  return (int)d; // want "this C-style cast converts to `int`"
}

template <typename T> int pick(T a, T b) {
  return (std::max<T>)(a, b) + (detail::sum<T>)(a, b);
}
"#,
    );
}
