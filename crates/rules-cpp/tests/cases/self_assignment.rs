use super::common;

use common::example;

#[test]
fn self_assignment() {
    example(
        "self-assignment",
        r#"
#define REG(p) ((p)->ctrl)

struct point {
  int x;
  int y;
  volatile int status;
  int cells[4];
};

struct regs;

void move(struct point *p, struct point q, int x, int *v, struct regs *r, int i)
{
  p->x = p->x; // want "`p->x` is assigned to itself"
  q.y = q.y; // want "`q.y` is assigned to itself"
  p->cells[i] = p->cells[i]; // want "`p->cells[i]` is assigned to itself"
  *v = *v; // want "`*v` is assigned to itself"
  p->x = x;
  x = x;
  p->status = p->status;
  r->ctrl = r->ctrl;
  REG(p) = REG(p);
  p->cells[i++] = p->cells[i++];
  p->x += p->x;
}
"#,
    );
}

#[test]
fn macros_and_branches_are_left_alone() {
    example(
        "self-assignment",
        r#"
#define CELL cells
#define SET(a, b) do { a = b; } while (0)

struct s {
  int cells[2];
  int n;
};

void f(struct s *p)
{
  p->CELL[0] = p->CELL[0];
  SET(p->n, p->n);
  if (p->n)
    p->n = p->n; // want "`p->n` is assigned to itself"
}
"#,
    );
}
