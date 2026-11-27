//! Name resolution on annotated examples.
//!
//! A comment at the end of a line says what names on the line resolve to, as a list of
//! `name:target`, where the target is
//!
//! - a line number: the variable whose first binding is on that line,
//! - `builtin` or `unknown`.
//!
//! A name listed once must resolve so wherever it occurs on the line as a name or as a
//! bound identifier; a name listed several times must occur that many times, and the
//! targets apply in order.

use std::collections::BTreeMap;

use tx0_python::kind::NAME;
use tx0_python_rules::scope::{BindingKind, ScopeKind, Scopes, Target};
use tx0_syntax::{SyntaxToken, SyntaxTree, TriviaClass};

fn line_of(text: &str, offset: u32) -> usize {
    text[..offset as usize].matches('\n').count() + 1
}

fn describe(text: &str, scopes: &Scopes<'_>, target: Target<'_>) -> String {
    match target {
        Target::Variable(var) => {
            let first = scopes.bindings(var).next().expect("a variable has a binding");
            line_of(text, first.name.text_range().start).to_string()
        }
        Target::Builtin(_) => "builtin".to_owned(),
        Target::Unknown => "unknown".to_owned(),
    }
}

/// The identifiers of a tree that are names, by line: the identifiers of `NAME` nodes
/// and those that resolve to something.
fn names<'a>(text: &str, tree: &'a SyntaxTree, scopes: &Scopes<'a>) -> BTreeMap<usize, Vec<SyntaxToken<'a>>> {
    let mut out: BTreeMap<usize, Vec<SyntaxToken<'a>>> = BTreeMap::new();
    for token in tree.root().tokens() {
        if token.parent().kind() == NAME || scopes.resolve_token(token) != Target::Unknown {
            out.entry(line_of(text, token.text_range().start)).or_default().push(token);
        }
    }
    out
}

fn check(text: &str) {
    let tree = tx0_python::parse(text.as_bytes());
    assert!(tree.errors().is_empty(), "{:?}", tree.errors());
    let scopes = Scopes::new(&tree);
    let names = names(text, &tree, &scopes);
    let mut problems = Vec::new();
    let mut annotated = 0;
    for token in tree.root().tokens() {
        for piece in token.leading_trivia().filter(|p| p.class() == TriviaClass::Comment) {
            let line = line_of(text, piece.text_range().start);
            let body = String::from_utf8_lossy(piece.text()).trim_start_matches('#').to_owned();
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

#[test]
fn module_names_and_builtins() {
    check(
        r"
import os
import os.path as osp, sys
from collections import OrderedDict as OD, deque
x = 1
print(x, len(y))  # print:builtin x:5 len:builtin y:unknown
os.getcwd(osp, sys, OD, deque)  # os:2 osp:3 sys:3 OD:4 deque:4
x += 1  # x:5
def x(): pass  # x:5
list = [len]  # list:10 len:builtin
__name__  # __name__:unknown
",
    );
}

#[test]
fn a_star_import_hides_the_builtins() {
    check(
        r"
from shapes import *
a = 1
print(a, len)  # print:unknown a:3 len:unknown
",
    );
}

#[test]
fn functions_bind_their_names_everywhere_in_their_body() {
    check(
        r"
x = 1
def f(a, b=x, *args, c: int = 2, **kwargs) -> x:  # f:3 a:3 b:3 x:2 args:3 c:3 int:builtin kwargs:3
    print(x)  # x:5
    x = a  # x:5 a:3
    return b, args, c, kwargs  # b:3 args:3 c:3 kwargs:3
def g():
    return x  # x:2
def h():
    for i in range(3):  # i:10 range:builtin
        with open(i) as handle:  # open:builtin i:10 handle:11
            pass
    try:
        pass
    except OSError as error:  # OSError:builtin error:15
        del handle  # handle:11
    import json  # json:17
    return error, json  # error:15 json:17
",
    );
}

#[test]
fn nested_functions_see_the_variables_of_enclosing_functions() {
    check(
        r"
def outer(a):
    b = 1
    def inner(c):
        return a + b + c  # a:2 b:3 c:4
    def shadow(a):
        return a  # a:6
    lam = lambda d, e=b: a + d + e  # lam:8 d:8 e:8 b:3 a:2
    return inner, shadow, lam  # inner:4 shadow:6 lam:8
",
    );
}

#[test]
fn global_and_nonlocal() {
    check(
        r"
counter = 0
def bump():
    global counter, fresh  # counter:2 fresh:6
    counter += 1  # counter:2
    fresh = 1  # fresh:6
def outer():
    total = 0
    def add(n):
        nonlocal total  # total:8
        total += n  # total:8 n:9
        def deeper():
            return total  # total:8
    return add
def reader():
    return fresh  # fresh:6
",
    );
}

#[test]
fn class_bodies_are_not_seen_by_their_methods() {
    check(
        r"
size = 1
class Box(Base, size=size):  # Box:3 Base:unknown size:2
    size = 2  # size:4
    double = size * 2  # double:5 size:4
    def area(self, scale=size):  # area:6 self:6 scale:6 size:4
        return size * scale  # size:2 scale:6
    squares = [size for _ in range(3)]  # squares:8 size:2 _:8 range:builtin
    first = [n for n in range(size)]  # first:9 n:9 range:builtin size:4
    class Inner:  # Inner:10
        value = size  # value:11 size:2
def factory(kind):
    class Made:
        label = kind  # label:14 kind:12
        def get(self):
            return kind, label  # kind:12 label:unknown
    return Made
",
    );
}

#[test]
fn comprehensions_are_scopes() {
    check(
        r"
x = 0
items = [x for x in range(x)]  # items:3 x:3 x:3 range:builtin x:2
pairs = {k: v for k, v in items}  # pairs:4 k:4 v:4 k:4 v:4 items:3
nested = [y for row in items for y in row if y]  # nested:5 y:5 row:5 items:3 y:5 row:5 y:5
gen = (z for z in items)  # gen:6 z:6 items:3
print(x)  # x:2
def f():
    total = [last := n for n in items]  # total:9 last:9 n:9 items:3
    return last  # last:9
",
    );
}

#[test]
fn walrus_in_a_comprehension_binds_outside_it() {
    check(
        r"
if any((found := n) > 2 for n in [1, 2, 3]):  # any:builtin found:2 n:2
    print(found)  # print:builtin found:2
",
    );
}

#[test]
fn match_patterns_bind_names() {
    check(
        r#"
from shapes import Point
Color = Point
def f(command):
    match command:  # command:4
        case [action, *rest]:  # action:6 rest:6
            return action, rest  # action:6 rest:6
        case Point(x=0, y=other) as point:  # Point:2 other:8 point:8
            return other, point  # other:8 point:8
        case {"key": value, **extra}:  # value:10 extra:10
            return value, extra  # value:10 extra:10
        case Color.RED:  # Color:3
            return None
"#,
    );
}

#[test]
fn type_parameters_have_their_own_scope() {
    check(
        r"
T = 1
def first[T](items: list[T]) -> T:  # first:3 T:3 items:3 list:builtin
    return items[0], T  # items:3 T:3
class Stack[T](list[T]):  # Stack:5 T:5 list:builtin
    top: T  # T:5 top:6
type Pair[K] = tuple[K, K]  # Pair:7 K:7 tuple:builtin
type Alias = T  # Alias:8 T:2
class Model:
    Kind = int  # Kind:10 int:builtin
    def method[V: Kind](self, v: V) -> Kind:  # method:11 V:11 Kind:10 self:11 v:11
        return Kind  # Kind:unknown
",
    );
}

#[test]
fn annotations_bind_only_plain_names() {
    check(
        r"
total = 0
def f():
    count: int  # count:4 int:builtin
    (total): int  # total:2 int:builtin
    return count, total  # count:4 total:2
",
    );
}

#[test]
fn scopes_and_bindings() {
    let text = "def f(a):\n    x = [a for a in a]\n    return x\nclass C:\n    def m(self): pass\n";
    let tree = tx0_python::parse(text.as_bytes());
    let scopes = Scopes::new(&tree);
    let token = |at: &str, nth: usize| {
        let offset = text.match_indices(at).nth(nth).expect("text exists").0;
        tree.token_at_offset(u32::try_from(offset).expect("small"))
    };
    let Target::Variable(x) = scopes.resolve_token(token("x", 1)) else { panic!("x is a variable") };
    assert_eq!(x.scope.kind, ScopeKind::Function);
    let kinds: Vec<BindingKind> = scopes.bindings(x).map(|b| b.kind).collect();
    assert_eq!(kinds, [BindingKind::Assignment]);
    assert_eq!(scopes.references(x).count(), 2);

    let comprehension = scopes.scope_of(token("a", 2).parent());
    assert_eq!(comprehension.kind, ScopeKind::Comprehension);
    let iterable = scopes.scope_of(token("a", 3).parent());
    assert_eq!(iterable.kind, ScopeKind::Function);
    assert_eq!(scopes.parent(comprehension), Some(iterable));

    let method = scopes.scope_of(token("pass", 0).parent());
    assert_eq!(method.kind, ScopeKind::Function);
    let class = scopes.parent(method).expect("a method is in a class");
    assert_eq!(class.kind, ScopeKind::Class);
    assert_eq!(scopes.parent(class).map(|s| s.kind), Some(ScopeKind::Module));
}
