//! The rules about integer and floating arithmetic and the order of evaluation.

use super::common;

use common::example;

#[test]
fn division_by_zero() {
    example(
        "division-by-zero",
        r#"
int split(int n, double d)
{
  int a = n / 0; // want "this divides by zero"
  n %= 0; // want "this divides by zero"
  d = d / 0.0;
  return a + n / 2 + (int)d;
}
"#,
    );
}

#[test]
fn constant_overflow() {
    example(
        "constant-overflow",
        r#"
long long millis(void)
{
  long long year = 365 * 24 * 60 * 60 * 1000; // want "this `int` arithmetic gives 31536000000"
  long long ok = 365LL * 24 * 60 * 60 * 1000;
  int day = 24 * 60 * 60;
  return year + ok + day + 0x7fffffff * 2;
}
"#,
    );
}

#[test]
fn shift_into_sign_bit() {
    example(
        "shift-into-sign-bit",
        r#"
unsigned int masks(void)
{
  unsigned int top = 1 << 31; // want "`1 << 31` shifts into the sign bit of an `int`"
  unsigned int ok = 1u << 31;
  unsigned int low = 1 << 30;
  return top | ok | low | (3 << 30); // want "`3 << 30` shifts into the sign bit of an `int`"
}
"#,
    );
}

#[test]
fn negative_left_shift() {
    example(
        "negative-left-shift",
        r#"
int mask(int n)
{
  return (-1 << n) | (~0u << n); // want "the negative value -1 is shifted left"
}
"#,
    );
}

#[test]
fn integer_division_to_floating() {
    example(
        "integer-division-to-floating",
        r#"
double ratio(int done, int total)
{
  double r = done / total; // want "this integer division drops the fraction"
  double half;
  half = 1 / 2; // want "this integer division drops the fraction"
  r = (double)done / total;
  return r + half;
}
"#,
    );
}

#[test]
fn floating_equality() {
    example(
        "floating-equality",
        r#"
int same(double a, double b, int i)
{
  if (a == b) // want "floating values are compared for exact equality"
    return 1;
  return a != 0.0 && i == 3;
}
"#,
    );
}

#[test]
fn floating_loop_counter() {
    example(
        "floating_loop_counter".replace('_', "-").as_str(),
        r#"
void steps(void (*f)(double))
{
  double x;
  int i;
  for (x = 0.0; x < 1.0; x += 0.1) // want "the loop counts with the floating variable `x`"
    f(x);
  for (i = 0; i < 10; i++)
    f(i / 10.0);
}
"#,
    );
}

#[test]
fn remainder_by_one() {
    example(
        "remainder-by-one",
        r#"
int odd(int n)
{
  return (n % 1) + (n % 2); // want "the remainder of a division by 1 is always 0"
}
"#,
    );
}

#[test]
fn unsequenced_modification() {
    example(
        "unsequenced-modification",
        r#"
int f(int a, int b);

int order(int i, int *a, int n)
{
  int j = 0;
  i = i++; // want "`i` is changed and used again in the same expression"
  a[n] = n++; // want "`n` is changed and used again in the same expression"
  j = f(j++, j); // want "`j` is changed and used again in the same expression"
  i = i + 1;
  a[n++] = 0;
  j = (n > 0) ? n++ : n;
  return i;
}
"#,
    );
}

#[test]
fn reversed_compound_assignment() {
    example(
        "reversed-compound-assignment",
        r#"
int add(int total, int n)
{
  total =+ n; // want "`=+` assigns a signed value; `+=` was probably meant"
  total =- 1; // want "`=-` assigns a signed value; `-=` was probably meant"
  total = -1;
  total = +n;
  total -= n;
  return total;
}
"#,
    );
}

#[test]
fn signed_one_bit_field() {
    example(
        "signed-one-bit-field",
        r#"
#include <stdbool.h>

struct flags {
  int ready : 1; // want "this one-bit field is signed and holds 0 and -1"
  signed int done : 1; // want "this one-bit field is signed and holds 0 and -1"
  unsigned int ok : 1;
  bool set : 1;
  int mode : 2;
};
"#,
    );
}

#[test]
fn bool_increment() {
    example(
        "bool-increment",
        r#"
void mark(int n) {
  bool seen = false;
  int count = 0;
  for (int i = 0; i < n; i++) {
    seen++; // want "the `bool` `seen` is incremented"
    count++;
  }
}
"#,
    );
}

#[test]
fn chained_comparison() {
    example(
        "chained-comparison",
        r#"
bool between(int a, int b, int c) {
  bool odd = a < b < c; // want "the comparisons are chained"
  return odd || (a < b && b < c);
}
"#,
    );
}
