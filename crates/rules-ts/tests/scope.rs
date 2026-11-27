//! Name resolution on annotated examples.
//!
//! A comment at the end of a line says what names on the line resolve to, as a list of
//! `name:target`, where the target is
//!
//! - a line number: the variable whose first declaration is on that line,
//! - `global` or `unknown`.
//!
//! A name listed once must resolve so wherever it occurs on the line as a name; a name
//! listed several times must occur that many times, and the targets apply in order.

use std::collections::BTreeMap;

use tx0_syntax::{SyntaxToken, SyntaxTree, TriviaClass};
use tx0_ts::Dialect;
use tx0_ts::kind::{NAME, NAME_REF};
use tx0_ts_rules::scope::{Access, BindingKind, ScopeKind, Scopes, Target};

fn line_of(text: &str, offset: u32) -> usize {
    text[..offset as usize].matches('\n').count() + 1
}

fn describe(text: &str, scopes: &Scopes<'_>, target: Target<'_>) -> String {
    match target {
        Target::Variable(var) => {
            let first = scopes.bindings(var).next().expect("a variable has a binding");
            line_of(text, first.name.text_range().start).to_string()
        }
        Target::Global(_) => "global".to_owned(),
        Target::Unknown => "unknown".to_owned(),
    }
}

/// The identifiers of a tree that are names, by line: those of `NAME` and `NAME_REF` nodes
/// and those that resolve to something.
fn names<'a>(text: &str, tree: &'a SyntaxTree, scopes: &Scopes<'a>) -> BTreeMap<usize, Vec<SyntaxToken<'a>>> {
    let mut out: BTreeMap<usize, Vec<SyntaxToken<'a>>> = BTreeMap::new();
    for token in tree.root().tokens() {
        let kind = token.parent().kind();
        if kind == NAME || kind == NAME_REF || scopes.resolve_token(token) != Target::Unknown {
            out.entry(line_of(text, token.text_range().start)).or_default().push(token);
        }
    }
    out
}

fn parse(text: &str, dialect: Dialect) -> SyntaxTree {
    let tree = tx0_ts::parse(text.as_bytes(), dialect);
    assert!(tree.errors().is_empty(), "{:?}", tree.errors());
    tree
}

fn check_in(text: &str, dialect: Dialect) {
    let tree = parse(text, dialect);
    let scopes = Scopes::new(&tree);
    let names = names(text, &tree, &scopes);
    let mut problems = Vec::new();
    let mut annotated = 0;
    for token in tree.root().tokens() {
        for piece in token.leading_trivia().filter(|p| p.class() == TriviaClass::Comment) {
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
                let found: Vec<String> = names
                    .get(&line)
                    .into_iter()
                    .flatten()
                    .filter(|t| t.text() == name.as_bytes())
                    .map(|t| describe(text, &scopes, scopes.resolve_token(*t)))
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

fn check(text: &str) {
    check_in(text, Dialect::JAVASCRIPT);
}

fn check_ts(text: &str) {
    check_in(text, Dialect::TYPESCRIPT);
}

#[test]
fn var_belongs_to_the_function_and_let_to_the_block() {
    check(
        r"
function f(flag) { // f:2 flag:2
  if (flag) { // flag:2
    var a = 1; // a:4
    let b = 2; // b:5
    const c = b; // c:6 b:5
  }
  for (var i = 0; i < 3; i++) {} // i:8 i:8 i:8
  return a + b + c + i; // a:4 b:unknown c:unknown i:8
}
f(a); // f:2 a:unknown
",
    );
}

#[test]
fn inner_declarations_hide_outer_ones_in_their_whole_block() {
    check(
        r"
let x = 1; // x:2
{
  x; // x:5
  let x = 2; // x:5
  {
    x; // x:5
  }
}
x; // x:2
for (let x = 0; x < 1; x++) { x; } // x:11 x:11 x:11 x:11
for (const x of [x]) {} // x:12 x:12
",
    );
}

#[test]
fn functions_and_their_names() {
    check(
        r"
use(later); // use:unknown later:3
function later(a, b = a, { c, d: [e = b] }, ...rest) { // later:3 a:3 b:3 c:3 e:3 rest:3
  return [a, b, c, e, rest, arguments]; // a:3 b:3 c:3 e:3 rest:3 arguments:unknown
}
const g = function inner(n) { return inner(n - 1); }; // g:6 inner:6 n:6 inner:6 n:6
inner; // inner:unknown
const h = function same(same) { return same; }; // h:8 same:8 same:8 same:8
const k = (p, q) => p + q + k; // k:9 p:9 q:9 p:9 q:9 k:9
const m = p => p; // m:10 p:10 p:10
",
    );
}

#[test]
fn catch_parameters_and_labels() {
    check(
        r"
let error = 0; // error:2
try {
  error; // error:2
} catch (error) { // error:5
  error; // error:5
} finally {
  error; // error:2
}
try {} catch ({ message }) { message; } // message:10 message:10
loop: for (;;) { break loop; } // loop:unknown loop:unknown
",
    );
}

#[test]
fn classes_and_their_members() {
    check(
        r"
class A extends Base { // A:2 Base:unknown
  static make() { return new A(); } // A:2
  method(x) { return x + y; } // x:4 x:4 y:unknown
  field = A; // A:2
  [key] = 1; // key:unknown
}
const B = class Named { m() { return Named; } }; // B:8 Named:8 Named:8
Named; // Named:unknown
",
    );
}

#[test]
fn imports_and_exports() {
    check(
        r"
import def, { a, b as c } from 'm'; // def:2 a:2 c:2
import * as ns from 'n'; // ns:3
def(a, c, ns, b); // def:2 a:2 c:2 ns:3 b:unknown
export { a, c as d }; // a:2 c:2
export default def; // def:2
",
    );
}

#[test]
fn well_known_globals() {
    check(
        r"
NaN; undefined; globalThis; Promise; window; // NaN:global undefined:global globalThis:global Promise:global window:unknown
function f(undefined) { return undefined; } // f:3 undefined:3 undefined:3
",
    );
}

#[test]
fn names_inside_with_are_unknown() {
    check(
        r"
var a = 1; // a:2
with (obj) { a; } // obj:unknown a:unknown
a; // a:2
",
    );
}

#[test]
fn shorthand_properties_and_jsx() {
    check(
        r"
const a = 1, Button = 2; // a:2 Button:2
const o = { a }; // o:3 a:2
const e = <Button a={a}><div /></Button>; // e:4 Button:2 a:2 Button:2
",
    );
}

#[test]
fn types_are_apart_from_values() {
    check_ts(
        r"
type T = number; // T:2
const T = 'value'; // T:2
interface Shape { size: Size } // Shape:4
let s: Shape = T as unknown as Shape; // s:5 Shape:4 T:2 Shape:4
import type { Only } from 'm'; // Only:6
Only; // Only:unknown
let o: Only; // o:8 Only:6
function id<U>(u: U): U { return u; } // id:9 U:9 u:9 U:9 U:9 u:9
enum E { A = 1, B = A << 1 } // E:10 A:10 A:10
namespace N { export const n = 1; } // N:11 n:11
let v: typeof s = N.n; // v:12 s:5 N:11
class C implements Shape { size = 1 } // C:13 Shape:4
type Mapped<K> = { [P in keyof K]: P }; // Mapped:14 K:14 K:14 P:14 P:14
",
    );
}

#[test]
fn accesses() {
    let text =
        "let a = 1, b, c, d;\na = 2; b += 1; c++; [d] = [a]; ({ a: b } = {}); for (c of []) {}\nf(a);\n";
    let tree = parse(text, Dialect::JAVASCRIPT);
    let scopes = Scopes::new(&tree);
    let accesses: Vec<(String, Access)> = scopes
        .variables()
        .flat_map(|v| {
            scopes.references(v).map(move |r| (String::from_utf8_lossy(v.name).into_owned(), r.access))
        })
        .collect();
    let expected = [
        ("a", Access::Declaration),
        ("a", Access::Write),
        ("a", Access::Read),
        ("a", Access::Read),
        ("b", Access::Declaration),
        ("b", Access::ReadWrite),
        ("b", Access::Write),
        ("c", Access::Declaration),
        ("c", Access::ReadWrite),
        ("c", Access::Write),
        ("d", Access::Declaration),
        ("d", Access::Write),
    ];
    let expected: Vec<(String, Access)> = expected.iter().map(|(n, a)| ((*n).to_owned(), *a)).collect();
    assert_eq!(accesses, expected);
}

#[test]
fn bindings_and_scopes() {
    let text = "var v; let l; const c = 1; function f(p) {} class K {}\ntry {} catch (e) {}\n";
    let tree = parse(text, Dialect::JAVASCRIPT);
    let scopes = Scopes::new(&tree);
    let kinds: Vec<(String, BindingKind, ScopeKind)> = scopes
        .variables()
        .map(|v| {
            let binding = scopes.bindings(v).next().expect("a binding");
            (String::from_utf8_lossy(v.name).into_owned(), binding.kind, v.scope.kind)
        })
        .collect();
    let expected = [
        ("v", BindingKind::Var, ScopeKind::File),
        ("l", BindingKind::Let, ScopeKind::File),
        ("c", BindingKind::Const, ScopeKind::File),
        ("f", BindingKind::Function, ScopeKind::File),
        ("p", BindingKind::Parameter, ScopeKind::Function),
        ("K", BindingKind::Class, ScopeKind::File),
        ("e", BindingKind::Catch, ScopeKind::Block),
    ];
    let expected: Vec<_> = expected.iter().map(|(n, b, s)| ((*n).to_owned(), *b, *s)).collect();
    assert_eq!(kinds, expected);
}

#[test]
fn uses_before_initialization() {
    let text = "f(); x; function g() { return x; }\nlet x = x;\nclass K extends K {}\nfunction f() {}\n";
    let tree = parse(text, Dialect::JAVASCRIPT);
    let scopes = Scopes::new(&tree);
    let early: Vec<(usize, String)> = tree
        .root()
        .tokens()
        .filter(|t| scopes.before_initialization(*t))
        .map(|t| (line_of(text, t.text_range().start), String::from_utf8_lossy(t.text()).into_owned()))
        .collect();
    let expected = [(1, "x"), (2, "x"), (3, "K")];
    let expected: Vec<(usize, String)> = expected.iter().map(|(l, n)| (*l, (*n).to_owned())).collect();
    assert_eq!(early, expected);
}

/// On every input of the parser's snapshot tests, each declaration resolves to the
/// variable it declares, each reference of a variable resolves back to it, and every node
/// is in some scope.
#[test]
fn resolution_is_consistent_on_the_parser_snapshots() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../lang-ts/tests/snapshots");
    let mut inputs: Vec<_> = std::fs::read_dir(&dir)
        .expect("read the snapshot directory")
        .map(|entry| entry.expect("read a snapshot entry").path())
        .filter(|path| path.extension().is_none_or(|extension| extension != "tree"))
        .collect();
    inputs.sort();
    assert!(!inputs.is_empty());
    for input in inputs {
        let name = input.file_name().unwrap().to_string_lossy().into_owned();
        let dialect = Dialect::from_path(&name).expect("a snapshot has a dialect");
        let text = std::fs::read(&input).expect("read a snapshot input");
        let tree = tx0_ts::parse(&text, dialect);
        let scopes = Scopes::new(&tree);
        for var in scopes.variables() {
            for binding in scopes.bindings(var) {
                assert_eq!(scopes.resolve_token(binding.name), Target::Variable(var), "{name}");
            }
            for reference in scopes.references(var) {
                assert_eq!(scopes.resolve_token(reference.token), Target::Variable(var), "{name}");
            }
        }
        for node in tree.root().descendants() {
            let _ = scopes.scope_of(node);
        }
    }
}
