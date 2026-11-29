//! The checks across calls and files, on small projects.

use tx0_c_rules::{pack_with, rules};
use tx0_rule::Rule;
use tx0_rule::testing::check_project_example;

fn rule(name: &str) -> Box<dyn Rule> {
    rules().into_iter().find(|r| r.info().id == format!("tx0/c:{name}")).expect("rule exists")
}

fn project(name: &str, files: &[(&str, &str)]) {
    let rule = rule(name);
    check_project_example(&[pack_with(Vec::new())], rule.as_ref(), files);
}

const NODES: &str = r"#include <stdlib.h>

struct node { struct node *next; int value; };

void node_free(struct node *n)
{
    if (!n)
        return;
    free(n);
}

void node_drop(struct node *n)
{
    node_free(n);
}

void node_reset(struct node *n)
{
    n->value = 0;
}

struct node *node_new(int value)
{
    struct node *n = malloc(sizeof *n);
    if (!n)
        return NULL;
    n->value = value;
    n->next = NULL;
    return n;
}

struct node *node_dup(struct node *from)
{
    return node_new(from->value);
}
";

#[test]
fn use_after_free_across_calls() {
    project(
        "use-after-free-across-calls",
        &[
            ("src/node.c", NODES),
            (
                "src/list.c",
                r#"#include <string.h>
struct node { struct node *next; int value; };
void node_free(struct node *n);
void node_drop(struct node *n);
void node_reset(struct node *n);

int pop(struct node *head)
{
    node_free(head);
    return head->value; // want "`head` is used after `node_free` freed it"
}

int pop_deep(struct node *head)
{
    node_drop(head);
    return head->value; // want "`head` is used after `node_drop` freed it"
}

int keep(struct node *head)
{
    node_reset(head);
    return head->value;
}

int maybe(struct node *head, int done)
{
    if (done)
        node_free(head);
    if (!done)
        return head->value;
    return 0;
}

int unknown(struct node *head)
{
    release_somewhere(head);
    return head->value;
}
"#,
            ),
        ],
    );
}

#[test]
fn allocators_by_convention() {
    project(
        "use-after-free-across-calls",
        &[(
            "src/info.c",
            r#"#include "zmalloc.h"
struct info { char *name; int seq; };

void info_free(struct info *ai)
{
    if (ai->name)
        zfree(ai->name);
    zfree(ai);
}

void zfree(void *ptr)
{
    void *real = (char *)ptr - 16;
    free(real);
}

void chunk_free(void *ptr)
{
    zfree(ptr);
}

int drop(struct info *ai, char *buf)
{
    info_free(ai);
    chunk_free(buf);
    int seq = ai->seq; // want "`ai` is used after `info_free` freed it"
    return seq + buf[0]; // want "`buf` is used after `chunk_free` freed it"
}
"#,
        )],
    );
}

#[test]
fn static_functions_of_the_file_come_first() {
    project(
        "use-after-free-across-calls",
        &[
            ("src/node.c", NODES),
            (
                "src/other.c",
                r"struct node { struct node *next; int value; };
static void node_free(struct node *n)
{
    n->value = 0;
}

int pop(struct node *head)
{
    node_free(head);
    return head->value;
}
",
            ),
        ],
    );
}

#[test]
fn double_free_across_calls() {
    project(
        "double-free-across-calls",
        &[
            ("src/node.c", NODES),
            (
                "src/list.c",
                r#"#include <stdlib.h>
struct node;
void node_free(struct node *n);
void node_reset(struct node *n);

void twice(struct node *a)
{
    node_free(a);
    free(a); // want "`a` is freed again after `node_free` freed it"
}

void other_way(struct node *a)
{
    free(a);
    node_free(a); // want "`a` is freed again after `node_free` freed it"
}

void both(struct node *a)
{
    node_free(a);
    node_free(a); // want "`a` is freed again after `node_free` freed it"
}

void fine(struct node *a)
{
    node_reset(a);
    free(a);
}
"#,
            ),
        ],
    );
}

#[test]
fn leak_across_calls() {
    project(
        "leak-across-calls",
        &[
            ("src/node.c", NODES),
            (
                "src/use.c",
                r#"struct node { struct node *next; int value; };
struct node *node_new(int value);
struct node *node_dup(struct node *from);
void node_free(struct node *n);
void keep_node(struct node *n);

int lost(int v)
{
    struct node *n = node_new(v);
    if (!n)
        return -1;
    if (v > 10)
        return 1; // want "the memory `node_new` allocated for `n` is not freed on this path"
    node_free(n);
    return 0;
}

int lost_deep(struct node *from)
{
    struct node *copy = node_dup(from);
    if (!copy)
        return -1;
    return copy->value; // want "the memory `node_dup` allocated for `copy` is not freed on this path"
}

struct node *returned(int v)
{
    struct node *n = node_new(v);
    return n;
}

void stored(int v)
{
    struct node *n = node_new(v);
    keep_node(n);
}

int handed_out(int v, struct node **out)
{
    struct node *n;
    n = node_new(v);
    if (!n)
        return -1;
    LOCK(v);
    *out = n;
    return 0;
}

struct node *node_find(int v);

int found_or_new(int v)
{
    struct node *n;
    n = node_find(v);
    if (n)
        return 0;
    LOCK(v);
    n = node_new(v);
    if (!n)
        return -1;
    LOCK(v);
    keep_node(n);
    return 0;
}

struct node *table[4];

int stored_through(struct node **out)
{
    int i;
    struct node *fmts = node_new(4);
    if (!fmts)
        return -1;
    for (i = 0; i < 4; i++)
        fmts[i].value = i;
    *out = fmts;
    return 0;
}

int stored_in_struct(struct node *holder)
{
    struct node *n = node_new(1);
    if (n == NULL)
        return -1;
    *holder = (struct node){ .next = n, .value = 1 };
    return 0;
}

int main(void)
{
    struct node *n = node_new(1);
    return n ? 0 : 1;
}
"#,
            ),
        ],
    );
}

#[test]
fn division_by_zero_across_calls() {
    project(
        "division-by-zero-across-calls",
        &[
            (
                "src/stats.c",
                r"int average(int total, int count)
{
    return total / count;
}

int average_checked(int total, int count)
{
    if (count == 0)
        return 0;
    return total / count;
}

int scaled(int total, int count)
{
    return average(total, count) * 2;
}

int ratio(double a, double b);

int none(void)
{
    return 0;
}
",
            ),
            (
                "src/report.c",
                r#"int average(int total, int count);
int average_checked(int total, int count);
int scaled(int total, int count);
int none(void);

int report(int total)
{
    int a = average(total, 0); // want "`average` divides by its second argument, which is 0 here"
    int b = average_checked(total, 0);
    int c = scaled(total, 0); // want "`scaled` divides by its second argument, which is 0 here"
    int d = average(total, 3);
    int n = none();
    int e = total / n;
    int m = none();
    if (m != 0)
        e += total / m;
    return a + b + c + d + e;
}
"#,
            ),
        ],
    );
}

#[test]
fn index_out_of_bounds_across_calls() {
    project(
        "index-out-of-bounds-across-calls",
        &[(
            "src/find.c",
            r#"static int find(const char *s, char c)
{
    for (int i = 0; s[i]; i++)
        if (s[i] == c)
            return i;
    return -1;
}

static int at(const int *values, int i)
{
    return values[i];
}

int first_field(const char *line, int *values)
{
    int colon = find(line, ':');
    int x = values[colon];
    int y = at(values, -1); // want "`at` uses its second argument as an index, and it is negative here"
    int z = at(values, 2);
    int k = find(line, ',');
    if (k >= 0)
        z += values[k];
    if (find(line, ';') != -1)
        z += values[find(line, ';')];
    return x + y + z;
}
"#,
        )],
    );
}
