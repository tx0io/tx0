//! The rules about allocation, freeing and the lifetime of memory.

use super::common;

use common::example;

#[test]
fn use_after_free() {
    example(
        "use-after-free",
        r#"
#include <stdlib.h>
#include <string.h>

struct node {
  node *next;
  int value;
  int get() const;
};

int after(node *n, char *buf, int k)
{
  free(n);
  memset(buf, 0, 4);
  return n->value; // want "`n` is used after it was freed"
}

void walk(node *n)
{
  free(n);
  n = n->next; // want "`n` is used after it was freed"
}

int method(node *n)
{
  delete n;
  return n->get(); // want "`n` is used after it was freed"
}

void fine(node *n, node *m, node *o)
{
  free(n);
  n = nullptr;
  free(m);
  m = static_cast<node *>(malloc(sizeof(*m)));
  m->value = 1;
  delete o;
  if (o)
    o->value = 2; // want "`o` is used after it was freed"
}

void paths(node *n, int k)
{
  if (k > 0)
    delete n;
  if (k > 3)
    n->value = 1; // want "`n` is used after it was freed"
}

void apart(node *n, int k)
{
  if (k)
    delete n;
  if (!k)
    n->value = 1;
}

void loop(node *head)
{
  for (node *n = head; n; n = n->next) { // want "`n` is used after it was freed"
    delete n;
  }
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

struct s {
  int len;
  const char *name;
};

int check(s *p, s *q)
{
  if (p == NULL && p->len > 0) // want "`p` is dereferenced where it is NULL"
    return 1;
  if (q || q->len) // want "`q` is dereferenced where it is NULL"
    return 2;
  return 0;
}

int body(s *p, s *q)
{
  if (!p) {
    printf("%s\n", p->name); // want "`p` is dereferenced where it is NULL"
    return 3;
  }
  if (p != nullptr && p->len > 0)
    return 4;
  if (!q) {
    q = p;
    return q->len;
  }
  return 0;
}

int assigned(int n)
{
  s *p = nullptr;
  if (n > 2)
    return 0;
  return p->len; // want "`p` is dereferenced where it is NULL"
}

s *find(int key);

struct maybe {
  explicit operator bool() const;
  int error() const;
};

int object(const maybe &m)
{
  if (m)
    return 0;
  return m.error();
}

int declared(int key)
{
  if (s *found = find(key))
    return found->len;
  if (auto *other = find(key + 1); other == nullptr)
    return other->len; // want "`other` is dereferenced where it is NULL"
  return 0;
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

#[test]
fn delete_form_mismatch() {
    example(
        "delete-form-mismatch",
        r#"
struct Node { int v; };

void churn(int n) {
  int *values = new int[n];
  delete values; // want "`values` is made with `new[]` and freed with `delete`"
  Node *node = new Node;
  delete[] node; // want "`node` is made with `new` and freed with `delete[]`"
  char *buffer;
  buffer = new char[16];
  delete[] buffer;
  Node *other = new Node;
  delete other;
}
"#,
    );
}

#[test]
fn smart_pointer_array_mismatch() {
    example(
        "smart-pointer-array-mismatch",
        r#"
#include <memory>

void own(int n) {
  std::unique_ptr<int> values(new int[n]); // want "owned by a `std::unique_ptr` of a single object"
  std::shared_ptr<char> text{new char[64]}; // want "`std::shared_ptr` of a single object"
  std::unique_ptr<int[]> fine(new int[n]);
  std::unique_ptr<int> one(new int(5));
  std::shared_ptr<unsigned char> buffer(new unsigned char[10], release_bytes);
  std::shared_ptr<char> lambda(new char[8], [](char *p) { delete[] p; });
}
"#,
    );
}

#[test]
fn null_check_before_delete() {
    example(
        "null-check-before-delete",
        r#"
struct Node { int v; };

void release(Node *node, Node *other) {
  if (node) // want "`delete` accepts a null pointer"
    delete node;
  if (other != nullptr) { // want "`delete` accepts a null pointer"
    delete other;
  }
  if (node)
    delete other;
}
"#,
    );
}

#[test]
fn unique_ptr_release_discarded() {
    example(
        "unique-ptr-release-discarded",
        r#"
#include <memory>

struct Node {};

Node *hand_over(std::unique_ptr<Node> owner, std::unique_ptr<Node> other) {
  owner.release(); // want "`owner.release()` drops the only pointer"
  return other.release();
}
"#,
    );
}

#[test]
fn delete_of_smart_pointer_get() {
    example(
        "delete-of-smart-pointer-get",
        r#"
#include <memory>

struct Node {};

void drop(std::unique_ptr<Node> owner, Node *raw) {
  delete owner.get(); // want "the object of `owner` is deleted while `owner` still owns it"
  delete raw;
}
"#,
    );
}

#[test]
fn smart_pointer_to_local() {
    example(
        "smart-pointer-to-local",
        r#"
#include <memory>

struct Node {};

void wrap() {
  Node local;
  std::unique_ptr<Node> owner{&local}; // want "the smart pointer will delete the local `local`"
  std::unique_ptr<Node> fine(new Node);
}
"#,
    );
}

#[test]
fn shared_ptr_from_this() {
    example(
        "shared-ptr-from-this",
        r#"
#include <memory>

struct Session {
  std::shared_ptr<Session> self() {
    return std::shared_ptr<Session>(this); // want "a `std::shared_ptr` is made from `this`"
  }
  void keep() {
    std::shared_ptr<Session> me(this); // want "made from `this`"
  }
};
"#,
    );
}

#[test]
fn smart_pointer_from_new() {
    example(
        "smart-pointer-from-new",
        r#"
#include <memory>

struct Node { explicit Node(int) {} };

void make() {
  std::unique_ptr<Node> a(new Node(1)); // want "the `std::unique_ptr` is initialized with `new`"
  std::shared_ptr<Node> b{new Node(2)}; // want "the `std::shared_ptr` is initialized with `new`"
  auto c = std::make_unique<Node>(3);
  std::unique_ptr<int[]> d(new int[4]);
}
"#,
    );
}

#[test]
fn owning_raw_pointer() {
    example(
        "owning-raw-pointer",
        r#"
#include <new>

struct Node {};

void build(void *buffer) {
  Node *node = new Node; // want "owned by a raw pointer"
  Node *placed = new (buffer) Node;
  delete node;
  placed->~Node();
}
"#,
    );
}

#[test]
fn c_memory_management() {
    example(
        "c-memory-management",
        r#"
#include <cstdlib>

void work(int n) {
  int *values = static_cast<int *>(std::malloc(n * sizeof(int))); // want "memory is managed with `malloc`"
  std::free(values); // want "memory is managed with `free`"
}
"#,
    );
}

#[test]
fn variable_length_array() {
    example(
        "variable-length-array",
        r#"
void fill(int n) {
  int values[n]; // want "the array's length `n` is a variable"
  const int k = 4;
  int fixed[k];
  values[0] = fixed[0] = 0;
}
"#,
    );
}

#[test]
fn memset_on_class_object() {
    example(
        "memset-on-class-object",
        r#"
#include <cstring>
#include <string>

class Record {
 public:
  void reset() { std::memset(this, 0, sizeof(*this)); } // want "`memset` treats an object of `Record` as plain bytes"
  std::string name;
  int id;
};

struct Plain {
  int a;
  int b;
};

void clear(Record &r, Plain &p) {
  Record copy;
  std::memcpy(&copy, &r, sizeof(Record)); // want "`memcpy` treats an object of `Record`"
  std::memset(&p, 0, sizeof(p));
}
"#,
    );
}

#[test]
fn null_check_after_new() {
    example(
        "null-check-after-new",
        r#"
#include <new>

struct Node {};

Node *make() {
  Node *node = new Node;
  if (node == nullptr) // want "`node` comes from `new`, which never returns null"
    return nullptr;
  Node *maybe = new (std::nothrow) Node;
  if (!maybe)
    return node;
  return maybe;
}
"#,
    );
}

#[test]
fn delete_void_pointer() {
    example(
        "delete-void-pointer",
        r#"
void release(void *handle, int *values) {
  delete static_cast<int *>(handle);
  delete handle; // want "`handle` is a `void *`"
  delete[] values;
}
"#,
    );
}

#[test]
fn member_delete_form_mismatch() {
    example(
        "member-delete-form-mismatch",
        r#"
class Buffer {
 public:
  explicit Buffer(int n) : data_(new char[n]), count_(new int(0)) {}
  ~Buffer() {
    delete data_; // want "the member `data_` is made with `new[]` and freed with `delete`"
    delete count_;
  }

 private:
  char *data_;
  int *count_;
};
"#,
    );
}

#[test]
fn allocation_function_without_pair() {
    example(
        "allocation-function-without-pair",
        r#"
#include <cstddef>

class Pooled {
 public:
  static void *operator new(std::size_t size); // want "`operator new` is defined without `operator delete`"
};

class Paired {
 public:
  static void *operator new(std::size_t size);
  static void operator delete(void *p);
};
"#,
    );
}

#[test]
fn smart_pointer_get_tested() {
    example(
        "smart-pointer-get-tested",
        r#"
#include <memory>

struct Node { int v; };

int value(const std::unique_ptr<Node> &node) {
  if (node.get() != nullptr) // want "tested through `get()`"
    return node->v;
  return 0;
}
"#,
    );
}

#[test]
fn smart_pointer_from_get() {
    example(
        "smart-pointer-from-get",
        r#"
#include <memory>

struct Node {};

void share(std::shared_ptr<Node> a) {
  std::shared_ptr<Node> b(a.get()); // want "the object of `a` gets a second owner"
  std::shared_ptr<Node> c = a;
}
"#,
    );
}
