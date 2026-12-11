mod common;

use common::example;

#[test]
fn return_local_address() {
    example(
        "return-local-address",
        r#"
struct point {
  int x;
  int y;
};

static int counter;

int *address(int param)
{
  int local = param;
  return &local; // want "the address of the local variable `local` is returned"
}

char *name(void)
{
  char buf[16];
  buf[0] = 0;
  return buf; // want "the address of the local variable `buf` is returned"
}

int *field(void)
{
  struct point p = { 1, 2 };
  return &p.y; // want "the address of the local variable `p` is returned"
}

char *element(int i)
{
  char text[8];
  return &text[i]; // want "the address of the local variable `text` is returned"
}

int *fine(int *out, struct point *q)
{
  static int kept;
  int *p = out;
  char *s = "text";
  if (q)
    return &q->x;
  if (s[0])
    return &counter;
  if (out)
    return p;
  return &kept;
}

int *param(int x)
{
  return &x;
}
"#,
    );
}

#[test]
fn in_tier_default_as_its_cplusplus_twin() {
    // A returned stack address is a bug wherever it is; `cpp:return-local-address` is in
    // tier default, so the hook reports the C rule too.
    let rule = tx0_c_rules::rules()
        .into_iter()
        .find(|r| r.info().id == "tx0/c:return-local-address")
        .expect("rule exists");
    assert_eq!(rule.info().tier, tx0_config::Tier::Default);
}
