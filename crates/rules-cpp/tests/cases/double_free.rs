use super::common;

use common::example;

#[test]
fn double_free() {
    example(
        "double-free",
        r#"
#include <stdlib.h>
#include <string.h>

void cleanup(void);
void reset(char **pp);

struct node { node *next; };

void twice(char *p, char *q, int n)
{
  free(p);
  free(p); // want "`p` is freed a second time"

  free(q);
  memset(&n, 0, sizeof(n));
  std::free(q); // want "`q` is freed a second time"
}

void paths(char *q, char *r, char *s, int n)
{
  free(q);
  cleanup();
  free(q); // want "`q` is freed a second time"

  free(r);
  if (n)
    r = nullptr;
  free(r); // want "`r` is freed a second time"

  free(s);
again:
  free(s); // want "`s` is freed a second time"
  if (n--)
    goto again;
}

void fine(char *p, char *t, int n)
{
  free(p);
  p = static_cast<char *>(malloc(4));
  free(p);

  if (n)
    free(t);
  if (!n)
    free(t);
}

void through_address(char *p)
{
  char **pp = &p;
  free(p);
  reset(pp);
  free(p);
}

void branches(char *p)
{
  free(p);
#ifdef REALLOC
  p = malloc(1);
#endif
  free(p);
}
"#,
    );
}

#[test]
fn delete_twice() {
    example(
        "double-free",
        r#"
void forget(char *&p);

struct node { node *next; };

void deleted(node *a, int *b, node *c, int n)
{
  delete a;
  if (n > 2)
    delete a; // want "`a` is deleted a second time"
  delete[] b;
  delete[] b; // want "`b` is deleted a second time"
  delete c;
  c = new node;
  delete c;
}

namespace ns {
struct holder {
  void drop(node *p)
  {
    delete p;
    for (int i = 0; i < 3; i++) {
    }
    delete p; // want "`p` is deleted a second time"
  }
};
}

void through_reference(char *p, char *q)
{
  free(p);
  forget(p);
  free(p);
  char *&alias = q;
  free(q);
  alias = nullptr;
  free(q);
}

void captured(node *p)
{
  auto clear = [&] { p = nullptr; };
  delete p;
  clear();
  delete p;
}

void thrown(node *p, int n)
{
  delete p;
  if (n)
    throw 1;
  p = nullptr;
  delete p;
}
"#,
    );
}
