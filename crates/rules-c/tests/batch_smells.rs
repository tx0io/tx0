//! Rules about readability, dead declarations and the size of code.

mod common;
mod fixes;

use common::{example, example_at, example_max};
use tx0_diagnostics::Applicability;

fn findings_at(name: &str, path: &str, text: &str) -> Vec<tx0_diagnostics::Finding> {
    let rule = common::rule(name);
    let effective = tx0_config::Effective {
        rule: rule.info().id.clone(),
        level: tx0_config::Level::Warning,
        params: rule.info().params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
        because: Vec::new(),
    };
    let today = tx0_diagnostics::suppress::Date { year: 2026, month: 1, day: 1 };
    let pack = tx0_c_rules::pack_with(Vec::new());
    tx0_rule::check_file(&pack, &[(rule.as_ref(), &effective)], path, text, today).findings
}

/// The text `line` makes for each number below `count`, joined.
fn lines(count: u32, line: impl Fn(u32) -> String) -> String {
    let mut out = String::new();
    for i in 0..count {
        out += &line(i);
    }
    out
}

#[test]
fn octal_literal() {
    example(
        "octal-literal",
        r#"
#include <sys/stat.h>

static const int codes[] = { 10, 010, 100 }; // want "`010` is octal, the number 8"

void setup(const char *path)
{
  int mode = 0644;
  chmod(path, 0755);
  mkdir(path, 0700);
  (void)mode;
}
"#,
    );
}

#[test]
fn variable_length_array() {
    example(
        "variable-length-array",
        r#"
enum { SIZE = 16 };

void fill(int n)
{
  char buf[n]; // want "this array's length is computed at run time"
  char fixed[SIZE];
  char other[64];
  buf[0] = fixed[0] = other[0];
}
"#,
    );
}

#[test]
fn unused_static_variable() {
    let text = "static int used_count;\nstatic int never_used;\nstatic int maybe __attribute__((unused));\nint f(void)\n{\n  return used_count;\n}\n";
    let found = findings_at("unused-static-variable", "a.c", text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("`never_used` is never used"));
    assert!(findings_at("unused-static-variable", "a.h", text).is_empty());
}

#[test]
fn unused_macro() {
    let text = "#define _GNU_SOURCE\n#include <stdio.h>\n#define USED 1\n#define UNUSED_ONE puts(\"x\")\n#define REG_CTRL 0x04\n#define IRQ_MASK (BIT(3) | 0x10UL)\n#define TWICE(x) ((x) * 2)\nint f(void)\n{\n  return USED;\n}\n";
    let found = findings_at("unused-macro", "a.c", text);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].message.contains("`UNUSED_ONE` is never used"));
    assert!(found[1].message.contains("`TWICE` is never used"));
    assert!(findings_at("unused-macro", "a.h", text).is_empty());
}

#[test]
fn source_file_included() {
    example(
        "source-file-included",
        r#"
#include "parser.c" // want "a source file is included here"
#include "parser.h"
#include <stdio.h>
int x;
"#,
    );
}

#[test]
fn reserved_identifier() {
    example(
        "reserved-identifier",
        r#"
#define __MY_HEADER_H // want "`__MY_HEADER_H` is a name reserved"
int _Count; // want "`_Count` is a name reserved"
int _lower;
static int helper(void)
{
  int __local = 1;
  return __local;
}
"#,
    );
}

#[test]
fn null_check_before_free() {
    example(
        "null-check-before-free",
        r#"
#include <stdlib.h>

void release(char *p, char *q, char *r)
{
  if (p) // want "`free` accepts NULL"
    free(p);
  if (q != NULL) { // want "`free` accepts NULL"
    free(q);
  }
  if (r) {
    free(r);
    r = NULL;
  }
}
"#,
    );
    let (out, applicabilities) = fixes::fixed(
        "null-check-before-free",
        "#include <stdlib.h>\nvoid f(char *p)\n{\n  if (p)\n    free(p);\n}\n",
    );
    assert_eq!(out, "#include <stdlib.h>\nvoid f(char *p)\n{\n  free(p);\n}\n");
    assert_eq!(applicabilities, [Applicability::Unsafe]);
}

#[test]
fn single_case_switch() {
    example(
        "single-case-switch",
        r#"
int pick(int k)
{
  switch (k) { // want "this `switch` has a single `case`"
  case 1:
    return 1;
  default:
    return 0;
  }
}
"#,
    );
}

#[test]
fn else_if_without_else() {
    example(
        "else-if-without-else",
        r#"
int sign(int x)
{
  int s = 0;
  if (x > 0)
    s = 1;
  else if (x < 0) // want "this chain of `else if` has no final `else`"
    s = -1;
  if (x > 10)
    s = 2;
  else if (x > 5)
    s = 3;
  else
    s = 4;
  return s;
}
"#,
    );
}

#[test]
fn strlen_emptiness_test() {
    example(
        "strlen-emptiness-test",
        r#"
#include <string.h>

int empty(const char *name, const char **list)
{
  if (strlen(name) == 0) // want "only the first character decides"
    return 1;
  return strlen(list[0]) > 0 || strlen(name) == 4; // want "only the first character decides"
}
"#,
    );
    let (out, applicabilities) = fixes::fixed(
        "strlen-emptiness-test",
        "#include <string.h>\nint f(const char *s)\n{\n  return strlen(s) != 0;\n}\n",
    );
    assert!(out.contains("return s[0] != '\\0';"), "{out}");
    assert_eq!(applicabilities, [Applicability::Unsafe]);
}

#[test]
fn unsigned_negation() {
    example(
        "unsigned-negation",
        r#"
long back(unsigned length, int n, unsigned char c)
{
  long offset = -length; // want "`length` is unsigned, so its negation is a large positive number"
  return offset - n + -c;
}
"#,
    );
}

#[test]
fn trigraph_in_string() {
    example(
        "trigraph-in-string",
        r#"
const char *a = "what??!"; // want "this is a trigraph"
const char *b = "what?\?!";
const char *c = "really??";
"#,
    );
}

#[test]
fn static_function_in_header() {
    let text = "#ifndef A_H\n#define A_H\nstatic int helper(void)\n{\n  return 1;\n}\nstatic inline int fast(void)\n{\n  return 2;\n}\n#endif\n";
    let found = findings_at("static-function-in-header", "a.h", text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("`helper` is defined in a header without `inline`"));
    assert!(findings_at("static-function-in-header", "a.c", text).is_empty());
}

#[test]
fn nesting_weighted_complexity() {
    let body = lines(9, |i| format!("  if (x > {i}) {{\n    if (y && z) {{\n      n++;\n    }}\n  }}\n"));
    let text = format!("int busy(int x, int y, int z)\n{{\n  int n = 0;\n{body}  return n;\n}}\n");
    let found = findings_at("nesting-weighted-complexity", "a.c", &text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("`busy` scores 36"), "{}", found[0].message);
    let small = "int calm(int x)\n{\n  if (x)\n    return 1;\n  return 0;\n}\n";
    assert!(findings_at("nesting-weighted-complexity", "a.c", small).is_empty());
}

#[test]
fn long_line() {
    let long = format!("int x = 1; /* {} */\nint y = 2;\n", "a".repeat(120));
    let found = findings_at("long-line", "a.c", &long);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("this line has 137 characters, more than 120"));
    let twice = format!("{long}{long}");
    let found = findings_at("long-line", "a.c", &twice);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.ends_with("; 1 more line is too long"), "{}", found[0].message);
}

#[test]
fn conditional_directive_depth() {
    let text = "#ifndef A_H\n#define A_H\n#ifdef A\n#ifdef B\n#ifdef C\n#ifdef D\nint deep;\n#endif\n#endif\n#endif\n#endif\n#endif\n";
    let found = findings_at("conditional-directive-depth", "a.h", text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("nested more than 4 deep"));
}

#[test]
fn too_many_fields() {
    let fields: String = lines(41, |i| format!("  int f{i};\n"));
    let text = format!("struct wide {{\n{fields}}};\nstruct narrow {{\n  int a, b;\n}};\n");
    let found = findings_at("too-many-fields", "a.c", &text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("`wide` has 41 fields, more than 40"));
}

#[test]
fn too_many_cases() {
    let cases: String = lines(51, |i| format!("  case {i}:\n    return {i};\n"));
    let text = format!("int pick(int k)\n{{\n  switch (k) {{\n{cases}  }}\n  return -1;\n}}\n");
    let found = findings_at("too-many-cases", "a.c", &text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("51 cases, more than 50"));
}

#[test]
fn too_many_locals() {
    let locals: String = lines(21, |i| format!("  int v{i} = {i};\n"));
    let text = format!("int many(void)\n{{\n{locals}  return v0;\n}}\n");
    let found = findings_at("too-many-locals", "a.c", &text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("`many` declares 21 local variables, more than 20"));
}

#[test]
fn unused_parameter() {
    let text = r"
static int scale(int value, int factor)
{
  return value * 2;
}

static int stub(int ignored)
{
}

static int marked(int value, int flags __attribute__((unused)))
{
  return value;
}

static int callback(int value, int spare)
{
  return value;
}

int exported(int value, int extra)
{
  return value;
}

struct ops { int (*run)(int, int); };
static const struct ops table = { .run = callback };

int use(void)
{
  return scale(1, 2) + stub(3) + marked(4, 5);
}
";
    let found = findings_at("unused-parameter", "a.c", text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("the parameter `factor` is never used"));
    assert!(findings_at("unused-parameter", "a.h", text).is_empty());
}

#[test]
fn parameter_reassigned() {
    example(
        "parameter-reassigned",
        r#"
int count_down(int len, int step)
{
  int total = 0;
  while (len > 0) {
    len -= step; // want "the parameter `len` is given a new value"
    total++;
    len--;
  }
  return total;
}
"#,
    );
}

#[test]
fn unused_static_variable_example() {
    example_at(
        "unused-static-variable",
        "a.c",
        r#"
static int used_count;
static int never_used; // want "`never_used` is never used"
static int maybe __attribute__((unused));

int count(void)
{
  return used_count;
}
"#,
    );
}

#[test]
fn unused_macro_example() {
    example_at(
        "unused-macro",
        "a.c",
        r#"
#define _GNU_SOURCE
#include <stdio.h>
#define USED 1
#define UNUSED_ONE puts("x") // want "`UNUSED_ONE` is never used"

int value(void)
{
  return USED;
}
"#,
    );
}

#[test]
fn static_function_in_header_example() {
    example_at(
        "static-function-in-header",
        "a.h",
        r#"
#ifndef A_H
#define A_H
static int helper(void) // want "`helper` is defined in a header"
{
  return 1;
}

static inline int fast(void)
{
  return 2;
}
#endif
"#,
    );
}

#[test]
fn nesting_weighted_complexity_example() {
    example_max(
        "nesting-weighted-complexity",
        3,
        r#"
int busy(int x, int y) // want "`busy` scores"
{
  if (x) {
    if (y) {
      while (x)
        x--;
    }
  }
  return x;
}

int calm(int x)
{
  if (x)
    return 1;
  return 0;
}
"#,
    );
}

#[test]
fn long_line_example() {
    example_max(
        "long-line",
        40,
        r#"
int short_line(int a);
int a_function_with_a_long_name(int first_value, int second_value); // want "characters, more than 40"
"#,
    );
}

#[test]
fn conditional_directive_depth_example() {
    example_max(
        "conditional-directive-depth",
        2,
        r#"
#ifdef A
#ifdef B
#ifdef C // want "nested more than 2 deep"
int deep;
#endif
#endif
int shallow;
#endif
"#,
    );
}

#[test]
fn too_many_fields_example() {
    example_max(
        "too-many-fields",
        3,
        r#"
struct wide { // want "`wide` has 4 fields, more than 3"
  int a;
  int b;
  int c;
  int d;
};

struct narrow {
  int a, b;
};
"#,
    );
}

#[test]
fn too_many_cases_example() {
    example_max(
        "too-many-cases",
        2,
        r#"
int pick(int k)
{
  switch (k) { // want "3 cases, more than 2"
  case 0:
    return 1;
  case 1:
    return 2;
  case 2:
    return 3;
  }
  switch (k) {
  case 0:
    return 4;
  }
  return 0;
}
"#,
    );
}

#[test]
fn too_many_locals_example() {
    example_max(
        "too-many-locals",
        2,
        r#"
int many(void) // want "`many` declares 3 local variables, more than 2"
{
  int a = 1;
  int b = 2;
  int c = 3;
  return a + b + c;
}

int few(void)
{
  int a = 1;
  return a;
}
"#,
    );
}
