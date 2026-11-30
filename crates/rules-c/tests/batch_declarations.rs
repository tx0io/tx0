//! Rules about declarations, their types and their storage.

mod common;

use common::example;

#[test]
fn several_declarators() {
    example(
        "several-declarators",
        r#"
int area(int w, int h)
{
  int width = w, height = h; // want "this declaration declares 2 names"
  return width * height;
}
"#,
    );
}

#[test]
fn function_declared_in_block() {
    example(
        "function-declared-in-block",
        r#"
int run(int x)
{
  int helper(int); // want "`helper` is declared inside a block"
  return helper(x);
}
"#,
    );
}

#[test]
fn extern_in_block() {
    example(
        "extern-in-block",
        r#"
int level(void)
{
  extern int verbose; // want "`verbose` is declared `extern` inside a block"
  return verbose;
}
"#,
    );
}

#[test]
fn extern_declaration_in_source() {
    example(
        "extern-declaration-in-source",
        r#"
extern int table_size; // want "`table_size` is declared `extern` in a source file"

int size(void)
{
  return table_size;
}
"#,
    );
}

#[test]
fn inline_without_storage_class() {
    example(
        "inline-without-storage-class",
        r#"
inline int twice(int x) // want "`twice` is `inline` without `static`, so no definition of it may be emitted"
{
  return 2 * x;
}

static inline int thrice(int x)
{
  return 3 * x;
}
"#,
    );
}

#[test]
fn uninitialized_const_local() {
    example(
        "uninitialized-const-local",
        r#"
int limit_of(int n)
{
  const int limit; // want "`limit` is `const` but has no initializer, so it never gets a value"
  const int max = 10;
  return n > max ? limit : n;
}
"#,
    );
}

#[test]
fn typedef_hides_pointer() {
    example(
        "typedef-hides-pointer",
        r#"
struct node { int value; };
typedef struct node *node_ref; // want "the type `node_ref` hides that it is a pointer"
typedef int (*compare_fn)(const void *, const void *);
typedef struct node node_t;
"#,
    );
}

#[test]
fn plain_int_bit_field() {
    example(
        "plain-int-bit-field",
        r#"
struct flags {
  int mode : 3; // want "this `int` bit-field is signed or not, as the compiler chooses"
  unsigned int level : 4;
  signed int delta : 4;
};
"#,
    );
}

#[test]
fn bit_field_of_narrow_type() {
    example(
        "bit-field-of-narrow-type",
        r#"
struct header {
  unsigned char kind : 4; // want "a bit-field of type `char` is an extension with layout chosen by the compiler"
  unsigned int size : 12;
};
"#,
    );
}

#[test]
fn zero_length_array() {
    example(
        "zero-length-array",
        r#"
struct packet {
  int length;
  char data[0]; // want "an array of length zero is an extension of GNU C"
};
"#,
    );
}

#[test]
fn one_element_trailing_array() {
    example(
        "one-element-trailing-array",
        r#"
struct message {
  int length;
  char text[1]; // want "this one-element array at the end of the struct may be used as a flexible array"
};
"#,
    );
}

#[test]
fn enum_partly_initialized() {
    example(
        "enum-partly-initialized",
        r#"
enum color {
  RED,
  GREEN = 5, // want "only some enumerators of this enum have values"
  BLUE
};
enum level { LOW = 1, MEDIUM, HIGH };
"#,
    );
}

#[test]
fn enumerator_value_repeated() {
    example(
        "enumerator-value-repeated",
        r#"
enum state {
  IDLE = 1,
  RUNNING,
  STOPPED = 2, // want "`STOPPED` has the value 2, as `RUNNING` does"
  DONE = 1
};
"#,
    );
}

#[test]
fn array_parameter_with_size() {
    example(
        "array-parameter-with-size",
        r#"
void fill(char buf[64], int n) // want "`buf` is a pointer; the length in its declaration is ignored"
{
  for (int i = 0; i < n; i++)
    buf[i] = 0;
}

void seal(const unsigned char key[static 32], unsigned char nonce[at_least 12]);
"#,
    );
}

#[test]
fn deep_pointer_nesting() {
    example(
        "deep-pointer-nesting",
        r#"
int count(char ***table) // want "`table` has more than two levels of pointers"
{
  return table != 0;
}
"#,
    );
}

#[test]
fn auto_storage_class() {
    example(
        "auto-storage-class",
        r#"
int sum(int a, int b)
{
  auto int total = a + b; // want "`auto` repeats the default storage of a local variable"
  return total;
}
"#,
    );
}
