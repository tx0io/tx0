//! The rules about allocation, freeing and the lifetime of memory.

mod common;

use common::example;

#[test]
fn use_after_free() {
    example(
        "use-after-free",
        r#"
#include <stdlib.h>
#include <string.h>

struct node { struct node *next; int value; };

int after(struct node *n, char *buf, int k)
{
  free(n);
  memset(buf, 0, 4);
  return n->value; // want "`n` is used after it was freed"
}

void walk(struct node *n)
{
  free(n);
  n = n->next; // want "`n` is used after it was freed"
}

void fine(struct node *n, struct node *m, struct node *o)
{
  free(n);
  n = NULL;
  free(m);
  m = malloc(sizeof(*m));
  m->value = 1;
  free(o);
  if (o)
    o->value = 2; // want "`o` is used after it was freed"
}

void paths(struct node *n, int k)
{
  if (k > 0)
    free(n);
  if (k > 3)
    n->value = 1; // want "`n` is used after it was freed"
}

void apart(struct node *n, int k)
{
  if (k)
    free(n);
  if (!k)
    n->value = 1;
}
"#,
    );
}

#[test]
fn free_pointer_offset() {
    example(
        "free-pointer-offset",
        r#"
#include <stdlib.h>

void release(char *p, int n)
{
  free(p + 1); // want "`free` is given a pointer into the middle of a block"
  free(p);
  free((char *)n + 1);
}

struct header { size_t size; };

/* an allocator with a header before each block gives back its start on purpose */
void release_block(struct header *h, char *data)
{
  free(h - 1);
  free(data - sizeof(size_t));
}
"#,
    );
}

#[test]
fn realloc_same_pointer() {
    example(
        "realloc-same-pointer",
        r#"
#include <stdlib.h>

struct buf { char *data; int size; };

int grow(char *p, struct buf *b, int n)
{
  char *q;
  p = realloc(p, n); // want "if `realloc` fails, `p` becomes NULL and the old block leaks"
  b->data = realloc(b->data, n); // want "if `realloc` fails, `b->data` becomes NULL"
  q = realloc(p, n * 2);
  return q != NULL;
}
"#,
    );
}

#[test]
fn discarded_allocation() {
    example(
        "discarded-allocation",
        r#"
#include <stdio.h>
#include <stdlib.h>

void leak(const char *path, int n)
{
  char *kept = malloc(n);
  malloc(n); // want "the result of `malloc` is discarded, so the memory can never be freed"
  fopen(path, "r"); // want "the result of `fopen` is discarded, so the file can never be closed"
  free(kept);
}
"#,
    );
}

#[test]
fn sizeof_pointer_allocation() {
    example(
        "sizeof-pointer-allocation",
        r#"
#include <stdlib.h>

struct item { int a, b, c, d; };

void make(int n)
{
  struct item *one = malloc(sizeof(one)); // want "`sizeof(one)` is the size of the pointer"
  struct item *many;
  struct item **list;
  many = malloc(n * sizeof(many)); // want "`sizeof(many)` is the size of the pointer"
  list = malloc(n * sizeof(list));
  many = malloc(n * sizeof(*many));
  free(one);
  free(many);
  free(list);
}
"#,
    );
}

#[test]
fn nested_sizeof() {
    example(
        "nested-sizeof",
        r#"
unsigned long sizes(int *a)
{
  return sizeof(sizeof(a)) + sizeof(a); // want "`sizeof` of a `sizeof` is the size of `size_t`"
}
"#,
    );
}

#[test]
fn allocation_size_product() {
    example(
        "allocation-size-product",
        r#"
#include <stdlib.h>

void *table(unsigned long rows, unsigned long cols)
{
  void *a = malloc(rows * cols); // want "the size given to `malloc` is a product that is not checked for overflow"
  void *b = malloc(16 * sizeof(int));
  void *c = calloc(rows, cols);
  free(b);
  free(c);
  return a;
}
"#,
    );
}

#[test]
fn allocation_size_product_of_constant_macros_and_characters() {
    example(
        "allocation-size-product",
        r#"
#include <stdlib.h>

#define COUNT (10 * 1000)
#define SHIFTED (1 << 4)
#define SCALED (COUNT * factor)

int factor;

void fill(unsigned long n)
{
  void *a = malloc(COUNT * sizeof(int));
  void *b = malloc(sizeof(long) * SHIFTED);
  void *c = malloc(sizeof(char) * (n + 1));
  void *d = malloc(sizeof(unsigned char) * n);
  void *e = malloc(1 * n);
  void *f = malloc(SCALED * n); // want "the size given to `malloc` is a product that is not checked for overflow"
  void *g = malloc(n * sizeof(short)); // want "the size given to `malloc` is a product that is not checked for overflow"
  free(a);
  free(b);
  free(c);
  free(d);
  free(e);
  free(f);
  free(g);
}
"#,
    );
}

#[test]
fn copy_onto_itself() {
    example(
        "copy-onto-itself",
        r#"
#include <string.h>

void copy(char *dst, char *src, int n)
{
  memcpy(dst, dst, n); // want "`memcpy` copies `dst` onto itself"
  strcpy(src, src); // want "`strcpy` copies `src` onto itself"
  memcpy(dst, src, n);
  memmove(dst, dst + 1, n);
}
"#,
    );
}

#[test]
fn sprintf_reads_destination() {
    example(
        "sprintf-reads-destination",
        r#"
#include <stdio.h>

void path(char *buf, const char *name, char *other)
{
  sprintf(buf, "%s/%s", buf, name); // want "`sprintf` reads `buf` while writing to it"
  snprintf(buf, 64, "%s.%d", buf, 1); // want "`snprintf` reads `buf` while writing to it"
  sprintf(buf, "%s/%s", other, name);
}
"#,
    );
}

#[test]
fn constant_size_exceeds_array() {
    example(
        "constant-size-exceeds-array",
        r#"
#include <stdio.h>
#include <string.h>

void fill(FILE *f, char param[8])
{
  char buf[16];
  int wide[16];
  memset(buf, 0, 32); // want "`memset` is given a size of 32 for `buf`, which holds 16 bytes"
  fgets(buf, 64, f); // want "`fgets` is given a size of 64 for `buf`, which holds 16 bytes"
  memset(buf, 0, 16);
  memset(wide, 0, 64);
  memset(param, 0, 32);
}
"#,
    );
}

#[test]
fn constant_index_out_of_bounds() {
    example(
        "constant-index-out-of-bounds",
        r#"
int table[4];

int pick(int *p)
{
  int local[2][3];
  int *end = &table[4];
  local[1][2] = 0;
  local[2][0] = 1; // want "index 2 is outside `local`, which has 2 elements"
  p[9] = 0;
  return table[4] + (end - p) + (int)sizeof(table[10]); // want "index 4 is outside `table`, which has 4 elements"
}
"#,
    );
}

#[test]
fn loop_past_array_end() {
    example(
        "loop-past-array-end",
        r#"
void clear(void)
{
  int buf[10];
  int other[11];
  int i;
  for (i = 0; i <= 10; i++) // want "`i` reaches 10, one past the end of `buf`"
    buf[i] = 0;
  for (int j = 0; j <= 10; j++) // want "`j` reaches 10, one past the end of `buf`"
    buf[j] = 1;
  for (i = 0; i <= 10; i++)
    other[i] = 0;
  for (i = 0; i < 10; i++)
    buf[i] = 0;
}
"#,
    );
}

#[test]
fn string_literal_write() {
    example(
        "string-literal-write",
        r#"
#include <string.h>

void change(void)
{
  char *name = "fixed";
  char *other = "moved";
  char copy[] = "copy";
  const char *kept = "kept";
  name[0] = 'F'; // want "this writes to the string literal `name` points to"
  other = copy;
  other[0] = 'M';
  copy[0] = 'C';
  (void)kept;
}

void copies(const char *src)
{
  char *dst = "x";
  strcpy(dst, src); // want "this writes to the string literal `dst` points to"
}
"#,
    );
}

#[test]
fn array_drops_terminator() {
    example(
        "array-drops-terminator",
        r#"
char code[3] = "abc"; // want "the string fills all 3 bytes of the array"
char tab[2] = "\t\n"; // want "the string fills all 2 bytes of the array"
char ok[4] = "abc";
char open[] = "abc";
"#,
    );
}

#[test]
fn scanf_unbounded_string() {
    example(
        "scanf-unbounded-string",
        r#"
#include <stdio.h>

void read_words(FILE *f, const char *line)
{
  char word[64];
  int n;
  scanf("%s", word); // want "`%s` lets `scanf` write any number of characters"
  fscanf(f, "%d %[^\n]", &n, word); // want "`%[` lets `fscanf` write any number of characters"
  sscanf(line, "%63s %*s %d%%", word, &n);
  sscanf(line, "%s", word);
  scanf("%ms", word);
}
"#,
    );
}

#[test]
fn sscanf_unbounded_string() {
    example(
        "sscanf-unbounded-string",
        r#"
#include <stdio.h>

void split(const char *line)
{
  char word[64];
  sscanf(line, "%s", word); // want "`%s` lets `sscanf` copy a word of any length"
  sscanf(line, "%63s", word);
}
"#,
    );
}

#[test]
fn unbounded_string_copy() {
    example(
        "unbounded-string-copy",
        r#"
#include <string.h>

void copy(char *dst, const char *src)
{
  char small[8];
  strcpy(dst, src); // want "`strcpy` does not know how large its destination is"
  strcat(dst, "!"); // want "`strcat` does not know how large its destination is"
  strcpy(small, "fits");
  strcpy(small, "does not fit"); // want "`strcpy` does not know how large its destination is"
}
"#,
    );
}

#[test]
fn unbounded_sprintf() {
    example(
        "unbounded-sprintf",
        r#"
#include <stdio.h>

void format(char *out, const char *name, int n)
{
  char num[16];
  char tiny[4];
  sprintf(out, "%s", name); // want "`sprintf` does not know how large its buffer is"
  sprintf(num, "%d", n);
  sprintf(tiny, "%d", n); // want "`sprintf` does not know how large its buffer is"
  snprintf(out, 8, "%s", name);
}
"#,
    );
}

#[test]
fn alloca_call() {
    example(
        "alloca-call",
        r#"
#include <alloca.h>

void stack(unsigned long n)
{
  char *p = alloca(n); // want "`alloca` cannot report that the stack is exhausted"
  p[0] = 0;
}
"#,
    );
}

#[test]
fn check_after_dereference() {
    example(
        "check-after-dereference",
        r#"
#include <stddef.h>

struct s { int len; };

int size(struct s *p, struct s *q)
{
  int n = p->len;
  n++;
  if (p == NULL) // want "`p` is tested for NULL after it was dereferenced"
    return -1;
  n += q->len;
  q = NULL;
  if (!q)
    return n;
  return n;
}
"#,
    );
}

#[test]
fn null_dereference() {
    example(
        "null-dereference",
        r#"
#include <stddef.h>
#include <stdio.h>

struct s { int len; const char *name; };

int check(struct s *p, struct s *q)
{
  if (p == NULL && p->len > 0) // want "`p` is dereferenced where it is NULL"
    return 1;
  if (q || q->len) // want "`q` is dereferenced where it is NULL"
    return 2;
  return 0;
}

int body(struct s *p, struct s *q)
{
  if (!p) {
    printf("%s\n", p->name); // want "`p` is dereferenced where it is NULL"
    return 3;
  }
  if (p != NULL && p->len > 0)
    return 4;
  if (!q) {
    q = p;
    return q->len;
  }
  return 0;
}

int assigned(int n)
{
  struct s *p = NULL;
  if (n > 2)
    return 0;
  return p->len; // want "`p` is dereferenced where it is NULL"
}

struct wide { struct { char data[8]; } body; };

long offset(char *end)
{
  struct wide *w = (void *)0;
  return end - w->body.data;
}
"#,
    );
}

#[test]
fn unchecked_allocation_use() {
    example(
        "unchecked-allocation-use",
        r#"
#include <stdlib.h>
#include <string.h>

struct s { int len; };

struct s *make(int n, const char *text)
{
  char *copy;
  struct s *p = malloc(sizeof(*p));
  p->len = n; // want "`p` is used without a test that `malloc` succeeded"
  copy = malloc(n);
  strcpy(copy, text); // want "`copy` is used without a test that `malloc` succeeded"
  copy = malloc(n);
  if (copy == NULL)
    return NULL;
  copy[0] = 0;
  return p;
}
"#,
    );
}

#[test]
fn leak_on_early_return() {
    example(
        "leak-on-early-return",
        r#"
#include <stdlib.h>
#include <string.h>

void keep(char *p);

int parse(const char *text, int max)
{
  char *buf = malloc(64);
  if (buf == NULL)
    return -1;
  memset(buf, 0, 64);
  if (strlen(text) > (unsigned long)max)
    return -2; // want "this returns without freeing `buf`"
  free(buf);
  return 0;
}

int forgotten(int n)
{
  char *p = malloc(n);
  if (!p)
    return -1;
  p[0] = 0;
  return 0; // want "this returns without freeing `p`"
}

int given(int n)
{
  char *p = malloc(n);
  keep(p);
  if (n > 4)
    return -1;
  return 0;
}

char *returned(int n)
{
  char *p = malloc(n);
  return p;
}

char *copied(const char *s, size_t n)
{
  char *p = malloc(n + 1);
  if (p == NULL)
    return NULL;
  p[n] = '\0';
  return memcpy(p, s, n);
}

int locked(char **out, int n)
{
  char *p;
  p = malloc(n);
  if (p == NULL)
    return -1;
  LOCK(n);
  *out = p;
  return 0;
}

int grown(char ***out, int n)
{
  char **v = NULL;
  int size = 0;
  for (int i = 0; i < n; i++) {
    if (i == size) {
      char **nv;
      size = size ? size * 2 : 8;
      nv = realloc(v, size * sizeof(char *));
      if (!nv)
        goto fail;
      v = nv;
    }
    char *s = malloc(4);
    if (s == NULL)
      goto fail;
    v[i] = s;
  }
  *out = v;
  return n;
fail:
  free(v);
  return -1;
}

int listed(char **out, const char *s, size_t n)
{
  char *p = malloc(n);
  if (p == NULL)
    return -1;
  out[0] = memcpy(p, s, n);
  return 0;
}
"#,
    );
}

#[test]
fn release_mismatch() {
    example(
        "release-mismatch",
        r#"
#include <stdio.h>
#include <stdlib.h>

void close_all(const char *path, int n)
{
  FILE *f = fopen(path, "r");
  char *p = malloc(n);
  FILE *g = fopen(path, "w");
  free(f); // want "`f` comes from `fopen` but is released with `free`"
  fclose(p); // want "`p` comes from `malloc` but is released with `fclose`"
  fclose(g);
}
"#,
    );
}

#[test]
fn erased_before_free() {
    example(
        "erased-before-free",
        r#"
#include <stdlib.h>
#include <string.h>

void drop(char *key, unsigned long n)
{
  memset(key, 0, n); // want "the compiler may remove this `memset`"
  free(key);
}

void kept(char *key, unsigned long n)
{
  memset(key, 1, n);
  free(key);
}
"#,
    );
}

/// A call with `true`, `false` or a compound literal as an argument does not hide the
/// function from the memory rules (raylib).
#[test]
fn double_free_after_a_call_with_a_bool_or_compound_literal() {
    example(
        "double-free",
        r#"
#include <stdbool.h>
#include <stdlib.h>
struct v { int a, b; };
void w(int *x, ...);
void g(int *x) {
  w(x, true);
  w(x, (struct v){ 0, 1 });
  char *p = malloc(8);
  free(p);
  free(p); // want "`p` is freed a second time"
}
"#,
    );
}
