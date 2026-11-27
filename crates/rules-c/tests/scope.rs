//! Name resolution on annotated examples.
//!
//! A comment at the end of a line says what names on the line resolve to, as a list of
//! `name:target`, where the target is
//!
//! - a line number: the declaration on that line,
//! - `macro`: a name defined as a macro,
//! - `unknown`: a name declared elsewhere or not settled.
//!
//! A name listed once must resolve so wherever it occurs on the line as a `NAME_REF` or a
//! type name; a name listed several times must occur that many times, and the targets
//! apply in order. A target may be followed by `?` for a declaration that is not certain,
//! because of conditional directives or a second declaration in the same scope.

use tx0_c::kind::{LINE_COMMENT, NAME_REF, TYPEDEF_NAME};
use tx0_c_rules::scope::{Scopes, Target};
use tx0_syntax::{SyntaxTree, TriviaClass};

fn line_of(text: &str, offset: u32) -> usize {
    text[..offset as usize].matches('\n').count() + 1
}

fn parse(text: &str) -> SyntaxTree {
    let tree = tx0_c::parse(text.as_bytes());
    assert!(tree.errors().is_empty(), "{:?}", tree.errors());
    tree
}

fn check(text: &str) {
    let tree = parse(text);
    let scopes = Scopes::new(&tree);
    let describe = |target: Target<'_>| match target {
        Target::Decl(decl) => {
            let line = line_of(text, decl.name.text_range().start).to_string();
            if decl.certain() { line } else { format!("{line}?") }
        }
        Target::Macro => "macro".to_owned(),
        Target::Unknown => "unknown".to_owned(),
    };
    let mut problems = Vec::new();
    let mut annotated = 0;
    for token in tree.root().tokens() {
        let comments = token.leading_trivia().filter(|p| p.class() == TriviaClass::Comment);
        for piece in comments.filter(|p| p.kind() == LINE_COMMENT) {
            let line = line_of(text, piece.text_range().start);
            let body = String::from_utf8_lossy(piece.text()).trim_start_matches('/').to_owned();
            let mut expected: Vec<(&str, Vec<&str>)> = Vec::new();
            for entry in body.split_whitespace() {
                let (name, target) = entry.split_once(':').expect("an annotation is name:target");
                match expected.iter_mut().find(|(n, _)| *n == name) {
                    Some((_, targets)) => targets.push(target),
                    None => expected.push((name, vec![target])),
                }
            }
            for (name, targets) in expected {
                annotated += 1;
                let found: Vec<String> = tree
                    .root()
                    .descendants()
                    .filter(|n| {
                        (n.kind() == NAME_REF || n.kind() == TYPEDEF_NAME) && n.text() == name.as_bytes()
                    })
                    .filter(|n| line_of(text, n.text_range().start) == line)
                    .map(|n| describe(scopes.resolve(n)))
                    .collect();
                let matches = match targets.as_slice() {
                    [one] => !found.is_empty() && found.iter().all(|f| f == one),
                    many => found.len() == many.len() && found.iter().zip(many).all(|(f, t)| f == t),
                };
                if !matches {
                    problems
                        .push(format!("line {line}: `{name}` resolves to {found:?}, expected {targets:?}"));
                }
            }
        }
    }
    assert!(annotated > 0, "the example has no annotations");
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
}

#[test]
fn blocks_parameters_and_file_scope() {
    check(
        r"
int g;
static int h = 1;
int f(int a, int b)
{
  int x = a + g; // a:4 g:2
  {
    int a = b; // b:4
    x += a + h; // x:6 a:8 h:3
  }
  for (int i = 0; i < a; i++) { // i:11 a:4
    int g = i; // i:11
    x += g; // x:6 g:12
  }
  x += g; // g:2
  return undeclared + x; // undeclared:unknown x:6
}
",
    );
}

#[test]
fn a_declaration_is_visible_from_its_declarator() {
    check(
        r"
int x;
void f(void)
{
  int x = x; // x:5
  int y = sizeof y; // y:6
}
int later(void)
{
  return z; // z:unknown
}
int z;
int after(void)
{
  return z; // z:12
}
",
    );
}

#[test]
fn prototype_parameters_and_array_sizes() {
    check(
        r"
int n;
void g(int n, int a[n]); // n:3
void h(int len, int a[len]) // len:4
{
  a[0] = len + n; // a:4 len:4 n:2
}
void sizes(int a[10], char b[])
{
  (void)sizeof a; // a:8
  (void)sizeof b; // b:8
}
",
    );
}

#[test]
fn knr_definitions() {
    check(
        r"
int old(a, b)
  int a;
  char *b;
{
  return a + *b; // a:3 b:4
}
",
    );
}

#[test]
fn typedefs_tags_enumerators_and_labels() {
    check(
        r"
typedef unsigned int count_t;
enum color { RED, GREEN = RED + 1, BLUE }; // RED:3
struct node { struct node *next; count_t n; }; // count_t:2
count_t total(struct node *p) // count_t:2
{
  enum { LOCAL = BLUE }; // BLUE:3
  count_t c = GREEN + LOCAL; // count_t:2 GREEN:3 LOCAL:7
  goto done;
done:
  return c + p->n; // c:8 p:5
}
",
    );
}

#[test]
fn macros_hide_declarations() {
    check(
        r"
#define LIMIT 10
#define max(a, b) ((a) > (b) ? (a) : (b))
int LIMIT_OK = 1;
int f(int x)
{
  int y = max(x, LIMIT); // max:macro x:5 LIMIT:macro
  return y + LIMIT_OK; // y:7 LIMIT_OK:4
}
#if 0
#define hidden 1
#endif
int hidden;
int g(void)
{
  return hidden; // hidden:macro
}
",
    );
}

#[test]
fn macro_uses_in_a_block_hide_the_names_they_are_given() {
    check(
        r"
int mask;
int list;
void f(void)
{
  int m = mask; // mask:2
  DECLARE_BITMAP(mask, 64);
  m += mask[0]; // mask:unknown m:6
  for_each_entry(list) {
    m++; // m:6
  }
  m += list; // list:unknown
}
int g(void)
{
  return mask; // mask:2
}
",
    );
}

#[test]
fn declarations_in_conditional_branches_are_uncertain() {
    check(
        r"
#ifdef WIDE
typedef long word_t;
#else
typedef int word_t;
#endif
#ifndef HEADER_H
#define HEADER_H
int guarded;
#endif
#if 0
int never;
#else
int always;
#endif
int f(word_t w) // word_t:5?
{
#ifdef SIGNED
  int n = 0;
#else
  unsigned n = 0;
#endif
  return n + w + guarded + always; // n:21? w:16 guarded:9 always:14
}
",
    );
}

#[test]
fn nested_functions_and_statement_expressions() {
    check(
        r"
int f(int a)
{
  int b = ({ int t = a; t + 1; }); // a:2 t:4
  int inner(int c) { return a + b + c; } // a:2 b:4 c:5
  return inner(b); // inner:5 b:4
}
",
    );
}

#[test]
fn nested_scopes_that_end_at_the_same_node() {
    check(
        r"
typedef int row_t[8];
void clear(int a[10], char name[], char *p, row_t row, int n)
{
  int local[4];
  memset(a, 0, sizeof a); // a:3
  memset(name, 0, sizeof(name)); // name:3
  memset(a, 0, sizeof(a[0]) * n); // a:3
  {
    int a[3];
    memset(a, 0, sizeof(a)); // a:10
  }
}
",
    );
}
