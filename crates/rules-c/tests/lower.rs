//! Lowering C to the IR: dumps of representative functions, which must verify.
//!
//! Real code is checked on request: every function of a directory of C sources must lower
//! to bodies that verify, as written and, where the directory has a `compile_commands.json`
//! or `compile_flags.txt`, in the expanded tree of its translation unit.
//!
//! ```text
//! TX0_C_CORPUS=~/src cargo test --release -p tx0-c-rules --test lower -- --ignored --nocapture
//! ```

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use tx0_c_rules::lower::Lowered;
use tx0_ir::{BodyFlags, verify};
use tx0_testkit::snapshot;

fn dump(source: &str) -> String {
    let tree = tx0_c::parse(source.as_bytes());
    assert!(tree.errors().is_empty(), "{:?}", tree.errors());
    let lowered = Lowered::new(&tree);
    let mut out = String::new();
    for lowered in &lowered.bodies {
        if let Err(error) = verify(&lowered.body) {
            panic!("{error}\n{}", lowered.body.dump());
        }
        let _ = writeln!(out, "{}", lowered.body.dump());
    }
    out
}

fn check(name: &str, source: &str) {
    snapshot(&format!("lower/{name}"), &format!("{source}\n----\n\n{}", dump(source)));
}

#[test]
fn variables() {
    check(
        "variables",
        r"
int sum(int n, int *p)
{
  int total;
  int i = 0;
  int kept;
  int *q = &kept;
  static int calls;
  char buf[4];
  calls++;
  total = 0;
  buf[0] = 1;
  *q = n;
  while (i < n) {
    total += p[i];
    i++;
  }
  return total + kept;
}
",
    );
}

#[test]
fn control_flow() {
    check(
        "control_flow",
        r"
#include <stdlib.h>

struct node { struct node *next; int value; };

int walk(struct node *n, int k)
{
  if (!n || n->value < 0)
    return -1;
  for (int i = 0; i < k; i++) {
    if (i == 3)
      continue;
    if (n->next == NULL)
      break;
    n = n->next;
  }
  switch (k) {
  case 0:
    k = 1;
  case 1:
    k++;
    break;
  default:
    goto out;
  }
  do {
    k--;
  } while (k > 0);
  if (k < -5)
    exit(1);
out:
  return k ? n->value : 0;
}
",
    );
}

#[test]
fn memory() {
    check(
        "memory",
        r"
#include <stdlib.h>
#include <assert.h>

struct buf { char *data; int len; };

struct buf *make(int len)
{
  struct buf *b = malloc(sizeof(*b));
  assert(b != NULL);
  b->data = (char *)malloc(len);
  b->len = len && b->data ? len : 0;
  free((void *)0);
  return b;
}
",
    );
}

fn c_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            c_files(&path, out);
        } else if path.extension().is_some_and(|extension| extension == "c") {
            out.push(path);
        }
    }
}

#[derive(Default)]
struct Counts {
    files: usize,
    bodies: usize,
    blocks: usize,
    opaque: usize,
    failures: usize,
    time: Duration,
    parse: Duration,
    resolve: Duration,
}

impl Counts {
    fn add(&mut self, what: &str, path: &Path, lowered: &Lowered) {
        for lowered in &lowered.bodies {
            self.bodies += 1;
            self.blocks += lowered.body.blocks.len();
            self.opaque += usize::from(lowered.body.flags.contains(BodyFlags::OPAQUE));
            if let Err(error) = verify(&lowered.body) {
                self.failures += 1;
                if self.failures <= 10 {
                    println!("{what}: {}: {}: {error}", path.display(), lowered.body.func);
                }
            }
        }
    }

    fn show(&self, what: &str) {
        println!(
            "{what}: {} files, {} bodies, {} blocks, {} opaque, {} failing verification, {:.0} ms lowering \
             (parse {:.0} ms, names {:.0} ms)",
            self.files,
            self.bodies,
            self.blocks,
            self.opaque,
            self.failures,
            self.time.as_secs_f64() * 1e3,
            self.parse.as_secs_f64() * 1e3,
            self.resolve.as_secs_f64() * 1e3,
        );
    }
}

#[test]
#[ignore = "needs TX0_C_CORPUS"]
fn corpus() {
    let roots = std::env::var("TX0_C_CORPUS").expect("TX0_C_CORPUS names directories");
    let mut written = Counts::default();
    let mut expanded = Counts::default();
    for root in roots.split(':') {
        let root = Path::new(root);
        let mut files = Vec::new();
        c_files(root, &mut files);
        let environment = tx0_c_rules::environment(root);
        for path in &files {
            let Ok(text) = fs::read_to_string(path) else { continue };
            let start = Instant::now();
            let tree = tx0_c::parse(text.as_bytes());
            let parsed = Instant::now();
            let scopes = tx0_c_rules::scope::Scopes::new(&tree);
            let resolved = Instant::now();
            let lowered = Lowered::new(&tree);
            let lowered_at = Instant::now();
            let _ = scopes;
            written.parse += parsed - start;
            written.resolve += resolved - parsed;
            written.time += lowered_at - resolved;
            written.files += 1;
            written.add("as written", path, &lowered);
            let Some(environment) = &environment else { continue };
            let relative = path.strip_prefix(root).unwrap_or(path).to_string_lossy().into_owned();
            if !environment.covers(&relative) {
                continue;
            }
            let Some(view) = environment.view(&relative, &text) else { continue };
            let Some(source) = tx0_c_rules::unit::expanded_text(&view) else { continue };
            let start = Instant::now();
            let tree = tx0_c::parse(source.as_bytes());
            let options = tx0_c_rules::lower::Options { expanded: true, noreturn: Vec::new() };
            let lowered = Lowered::with_scopes(&tree, &tx0_c_rules::scope::Scopes::new(&tree), &options);
            expanded.time += start.elapsed();
            expanded.files += 1;
            expanded.add("expanded", path, &lowered);
        }
    }
    written.show("as written");
    expanded.show("expanded");
    assert_eq!(written.failures + expanded.failures, 0);
}

#[test]
#[ignore = "for looking at one file"]
fn debug_dump() {
    let path = std::env::var("TX0_C_FILE").expect("TX0_C_FILE");
    let text = fs::read(&path).expect("read");
    let tree = tx0_c::parse(&text);
    for lowered in &Lowered::new(&tree).bodies {
        if std::env::var("TX0_C_FUNC").is_ok_and(|f| *lowered.body.func.path == *f) {
            println!("{}", lowered.body.dump());
        }
    }
}

#[test]
#[ignore = "for looking at one file"]
fn debug_expanded() {
    let root = std::env::var("TX0_C_ROOT").expect("TX0_C_ROOT");
    let path = std::env::var("TX0_C_FILE").expect("TX0_C_FILE");
    let text = fs::read_to_string(Path::new(&root).join(&path)).expect("read");
    let environment = tx0_c_rules::environment(Path::new(&root)).expect("an environment");
    let view = environment.view(&path, &text).expect("a view");
    let source = tx0_c_rules::unit::expanded_text(&view).expect("a unit");
    let tree = tx0_c::parse(source.as_bytes());
    let options = tx0_c_rules::lower::Options { expanded: true, noreturn: Vec::new() };
    for lowered in &Lowered::with_scopes(&tree, &tx0_c_rules::scope::Scopes::new(&tree), &options).bodies {
        if std::env::var("TX0_C_FUNC").is_ok_and(|f| *lowered.body.func.path == *f) {
            let range = tree.node(lowered.node).text_range();
            println!("{}", &source[range.start as usize..range.end as usize]);
            println!("{}", lowered.body.dump());
        }
    }
}

#[test]
fn functions_that_do_not_return_are_found_by_declaration_and_by_body() {
    let source = "#define THROW(L, c) longjmp((c)->b, 1)\n\
                  #define CHECK(x) if (!(x)) abort()\n\
                  __dead void usage(void);\n\
                  G_NORETURN void bail(const char *why);\n\
                  int is_noreturn(int f);\n\
                  static void die(const char *m) { report(m); exit(1); }\n\
                  static void stop(void) { cleanup(); die(\"stop\"); }\n\
                  static void maybe(int x) { if (x) exit(1); }\n\
                  static int early(int x) { if (x) return 1; abort(); }\n\
                  static void fail(int x) { if (x) { THROW(l, j); } else { cleanup(); exit(1); } }\n\
                  static void half(int x) { if (x) { exit(1); } else { cleanup(); } }\n\
                  static void chain(int x) { if (x == 1) { abort(); } else if (x == 2) { exit(2); } else { stop(); } }\n\
                  static void open_end(int x) { if (x == 1) { abort(); } else if (x == 2) { exit(2); } }\n";
    let tree = tx0_c::parse(source.as_bytes());
    let names = tx0_c_rules::lower::noreturn_names(tree.root().tokens().map(tx0_syntax::SyntaxToken::text));
    let names: Vec<&str> = names.iter().map(|n| std::str::from_utf8(n).unwrap()).collect();
    assert_eq!(names, ["THROW", "bail", "chain", "die", "fail", "stop", "usage"]);
}
