use super::common;

use common::example;

#[test]
fn duplicate_case() {
    example(
        "duplicate-case",
        r#"
enum color { RED, GREEN, BLUE = 4, CYAN };

enum flags {
  F_A = 1 << 0,
  F_B = 1 << 1,
  F_C = F_A | F_B,
};

int name(int c, int f, int ch)
{
  switch (c) {
  case RED:
    return 0;
  case GREEN:
    return 1;
  case 1: // want "the case `1` has the value 1 of an earlier case"
    return 2;
  case CYAN:
    return 3;
  case 2 + 3: // want "the case `2 + 3` has the value 5 of an earlier case"
    return 4;
  }
  switch (f) {
  case F_C:
    return 5;
  case 3: // want "the case `3` has the value 3 of an earlier case"
    return 6;
  case F_A:
    switch (ch) {
    case 'a':
      return 7;
    case 1:
      return 8;
    }
    return 9;
  }
  switch (ch) {
  case 'A':
    return 10;
  case 65: // want "the case `65` has the value 65 of an earlier case"
    return 11;
  case '\n':
    return 12;
  }
  return -1;
}
"#,
    );
}

#[test]
fn values_that_depend_on_directives_are_not_compared() {
    example(
        "duplicate-case",
        r"
#define LIMIT 3

enum mode {
  M_ONE = 1,
#ifdef EXTRA
  M_EXTRA,
#endif
  M_NEXT,
};

int f(int m)
{
  switch (m) {
  case M_ONE:
    return 1;
  case M_NEXT:
    return 2;
  case 2:
    return 3;
#ifdef BIG
  case 1:
    return 4;
#endif
  case LIMIT:
    return 5;
  case 3:
    return 6;
  }
  return 0;
}
",
    );
}
