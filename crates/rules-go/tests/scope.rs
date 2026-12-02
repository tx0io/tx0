//! Name resolution on annotated examples.
//!
//! A comment right after a name says what the name must resolve to:
//!
//! - `/*3*/`: the declaration of the same name on line 3,
//! - `/*import fmt*/`: the import of the path `fmt`,
//! - `/*builtin*/` and `/*unknown*/`.
//!
//! A name followed by a comment is either a `NAME` node or the first identifier of a
//! `TYPE_NAME`. A comment `/*label 5*/` after the label of a `break`, `continue` or `goto`
//! names the line of the labeled statement.

use tx0_go::kind::{ASSIGN_STMT, NAME, PARAM_DECL, RANGE_CLAUSE, SHORT_VAR_DECL, TYPE_NAME, VAR_SPEC};
use tx0_go_rules::scope::{DeclKind, Scopes, Target};
use tx0_syntax::{SyntaxNode, SyntaxTree, TextRange, TriviaClass};

fn line_of(text: &str, offset: u32) -> usize {
    text[..offset as usize].matches('\n').count() + 1
}

fn describe(text: &str, target: Target<'_>) -> String {
    match target {
        Target::Import(import) => format!("import {}", String::from_utf8_lossy(import.path)),
        Target::Decl(decl) => line_of(text, decl.name.text_range().start).to_string(),
        Target::Builtin(_) => "builtin".to_owned(),
        Target::Unknown => "unknown".to_owned(),
    }
}

/// The annotation comments of a tree, with the range of each.
fn annotations(tree: &SyntaxTree) -> Vec<(TextRange, String)> {
    tree.root()
        .tokens()
        .flat_map(tx0_syntax::SyntaxToken::leading_trivia)
        .filter(|piece| piece.class() == TriviaClass::Comment && piece.text().starts_with(b"/*"))
        .map(|piece| {
            let body = String::from_utf8_lossy(piece.text());
            (piece.text_range(), body.trim_start_matches("/*").trim_end_matches("*/").to_owned())
        })
        .collect()
}

fn check(text: &str) {
    let tree = tx0_go::parse(text.as_bytes());
    assert!(tree.errors().is_empty(), "{:?}", tree.errors());
    let scopes = Scopes::new(&tree);
    let mut problems = Vec::new();
    let annotations = annotations(&tree);
    assert!(!annotations.is_empty(), "the example has no annotations");
    for (range, expected) in annotations {
        let ident = std::iter::successors(tree.token_at_offset(range.start).prev_token(), |t| t.prev_token())
            .find(|t| !t.text().is_empty())
            .expect("a name before the comment");
        let parent: SyntaxNode<'_> = ident.parent();
        let line = line_of(text, range.start);
        let name = String::from_utf8_lossy(ident.text());
        let found = if let Some(label) = expected.strip_prefix("label ") {
            let stmt = scopes
                .label(parent)
                .map_or("none".to_owned(), |s| line_of(text, s.text_range().start).to_string());
            if stmt != label {
                problems.push(format!("line {line}: label `{name}` is {stmt}, expected {label}"));
            }
            continue;
        } else if parent.kind() == NAME {
            scopes.resolve(parent)
        } else if parent.kind() == TYPE_NAME {
            scopes.resolve_type_name(parent)
        } else {
            panic!("line {line}: `{name}` is neither a name nor a type name");
        };
        if let Target::Decl(decl) = found {
            assert_eq!(decl.name.text(), ident.text(), "line {line}: resolved to another name");
        }
        let found = describe(text, found);
        if found != expected {
            problems.push(format!("line {line}: `{name}` resolves to {found}, expected {expected}"));
        }
    }
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
}

#[test]
fn imports() {
    check(
        r#"package p

import (
	"fmt"
	str "strings"
	_ "embed"
	"k8s.io/api/core/v1"
	"example.com/mod/v2"
	"gopkg.in/yaml.v3"
)

func f() {
	fmt/*import fmt*/.Println(str/*import strings*/.ToUpper("x"))
	_ = v1/*import k8s.io/api/core/v1*/.Pod{}
	_ = mod/*import example.com/mod/v2*/.X
	_ = v2/*unknown*/.X
	_ = yaml/*import gopkg.in/yaml.v3*/.Marshal
	_ = strings/*unknown*/.ToUpper
	_ = embed/*unknown*/.FS{}
	var b fmt/*import fmt*/.Stringer
	_ = b/*20*/
	_ = len/*builtin*/
}
"#,
    );
}

#[test]
fn an_import_without_a_known_name_keeps_the_universe() {
    // the tester's case: `go-isatty` gives no name, and `true` must stay the constant
    check(
        r#"package p

import "github.com/mattn/go-isatty"

func f() {
	_ = true/*builtin*/
	_ = len/*builtin*/("x")
}
"#,
    );
}

#[test]
fn a_dot_import_hides_the_universe() {
    check(
        r#"package p

import . "strings"

func f() {
	_ = ToUpper/*unknown*/("x")
	_ = len/*unknown*/("x")
}
"#,
    );
}

#[test]
fn package_level_names_are_visible_before_their_declaration() {
    check(
        r#"package p

import "fmt"

func f() int {
	g/*12*/()
	return limit/*10*/ + T/*11*/(0).n
}

const limit = 10
type T struct{ n int }
func g() {}
func init() {}
func (T) m() {}

var _ = init/*unknown*/
var _ = m/*unknown*/
var other = fmt/*import fmt*/.Sprint(limit/*10*/)
"#,
    );
}

#[test]
fn locals_shadow_imports_and_builtins() {
    check(
        r#"package p

import "fmt"

func f(len int) {
	_ = len/*5*/
	{
		fmt := 1
		_ = fmt/*8*/
	}
	_ = fmt/*import fmt*/.Sprint
	_ = cap/*builtin*/
	var nil = 0
	_ = nil/*13*/
	_ = true/*builtin*/
	var e error/*builtin*/
	_ = e/*16*/
}
"#,
    );
}

#[test]
fn a_local_declaration_starts_after_its_specification() {
    check(
        r"package p

var x = 1

func f() {
	x := x/*3*/ + 1
	_ = x/*6*/
	var y, z = z/*unknown*/, x/*6*/
	_, _ = y/*8*/, z/*8*/
	const c = c/*unknown*/
	type L struct{ next *L/*11*/ }
	_ = L/*11*/{}
	_ = c/*10*/
}
",
    );
}

#[test]
fn short_variable_declarations_reuse_names_of_the_same_block() {
    check(
        r"package p

func f(err error) (n int) {
	a, err/*3*/ := g()
	n/*3*/, b := g()
	if true {
		c, err/*7*/ := g()
		_, _, _ = a/*4*/, c/*7*/, err/*7*/
	}
	_, _ = b/*5*/, err/*3*/
	a/*4*/, d := 1, 2
	_ = d/*11*/
}
",
    );
}

#[test]
fn statement_scopes() {
    check(
        r"package p

func f(v int) {
	if v := v/*3*/ + 1; v/*4*/ > 0 {
		_ = v/*4*/
	} else if w := v/*4*/; w/*6*/ > 0 {
		_ = w/*6*/
	} else {
		_, _ = v/*4*/, w/*6*/
	}
	_ = w/*unknown*/
	for i := 0; i/*12*/ < v/*3*/; i/*12*/++ {
		i := i/*12*/
		_ = i/*13*/
	}
	for k, v := range v/*3*/ {
		_, _ = k/*16*/, v/*16*/
	}
	switch s := v/*3*/; s/*19*/ {
	case 1:
		s := 2
		_ = s/*21*/
	default:
		_ = s/*19*/
	}
	switch t := any(v/*3*/).(type) {
	case int:
		_ = t/*26*/
	case string:
		if t := t/*26*/; true {
			_ = t/*30*/
		}
		_ = t/*26*/
	}
	select {
	case m := <-ch/*unknown*/:
		_ = m/*36*/
	case ch/*unknown*/ <- v/*3*/:
		_ = m/*unknown*/
	}
}
",
    );
}

#[test]
fn function_literals_close_over_outer_names() {
    check(
        r"package p

func f(a int) func(int) int {
	b := 2
	return func(a int) (r int) {
		r/*5*/ = a/*5*/ + b/*4*/
		go func() { _ = r/*5*/ }()
		return
	}
}

var g = func(x int) int { return x/*12*/ }
",
    );
}

#[test]
fn receivers_and_type_parameters() {
    check(
        r"package p

type List[T any] struct {
	next *List/*3*/[T/*3*/]
	val  T/*3*/
}

func (l *List/*3*/[E]) Push(v E/*8*/) *List/*3*/[E/*8*/] {
	_ = l/*8*/
	var zero E/*8*/
	_ = zero/*10*/
	return nil/*builtin*/
}

func Map[S ~[]E, E any, R any](s S/*15*/, f func(E/*15*/) R/*15*/) []R/*15*/ {
	_ = T/*unknown*/
	return nil
}
",
    );
}

#[test]
fn struct_keys_and_selectors_are_not_resolved() {
    check(
        r"package p

type S struct{ a, b int }

func f(a int) S {
	m := map[int]int{a/*unknown*/: a/*5*/}
	_ = m/*6*/
	return S{a/*unknown*/: a/*5*/, b/*unknown*/: 1}
}
",
    );
}

#[test]
fn labels() {
    check(
        r"package p

func f() {
outer:
	for {
		for {
			break outer/*label 4*/
		}
		continue outer/*label 4*/
	}
	goto end/*label 15*/
	func() {
		goto end/*label none*/
	}()
end:
	func() {
	end:
		goto end/*label 17*/
	}()
}
",
    );
}

#[test]
fn declarations_carry_their_kind_type_and_value() {
    let text = r#"package p

import "sync"

var wg sync.WaitGroup
var a, b = 1, f()
var c, d = f2()

func (r *R) f(n int, rest ...string) (err error) {
	x, y := 1, "s"
	for i := range n {
		_ = i
	}
	_, _, _, _, _, _, _, _, _, _ = wg, a, b, c, n, rest, err, x, y, r
	return nil
}
"#;
    let tree = tx0_go::parse(text.as_bytes());
    let scopes = Scopes::new(&tree);
    let show = |node: Option<SyntaxNode<'_>>| node.map(|n| String::from_utf8_lossy(n.text()).into_owned());
    let declared = |name: &str| {
        let used =
            tree.root().descendants().filter(|n| n.kind() == NAME && n.text() == name.as_bytes()).last();
        match scopes.resolve(used.expect("a use")) {
            Target::Decl(decl) => {
                (decl.kind, decl.node.kind(), show(decl.ty), show(decl.value), decl.package_level)
            }
            other => panic!("`{name}` resolves to {other:?}"),
        }
    };
    let some = |s: &str| Some(s.to_owned());
    assert_eq!(declared("wg"), (DeclKind::Var, VAR_SPEC, some("sync.WaitGroup"), None, true));
    assert_eq!(declared("a"), (DeclKind::Var, VAR_SPEC, None, some("1"), true));
    assert_eq!(declared("b"), (DeclKind::Var, VAR_SPEC, None, some("f()"), true));
    assert_eq!(declared("c"), (DeclKind::Var, VAR_SPEC, None, None, true));
    assert_eq!(declared("r"), (DeclKind::Receiver, PARAM_DECL, some("*R"), None, false));
    assert_eq!(declared("n"), (DeclKind::Param, PARAM_DECL, some("int"), None, false));
    assert_eq!(declared("rest"), (DeclKind::Param, PARAM_DECL, None, None, false));
    assert_eq!(declared("err"), (DeclKind::Result, PARAM_DECL, some("error"), None, false));
    assert_eq!(declared("x"), (DeclKind::Var, SHORT_VAR_DECL, None, some("1"), false));
    assert_eq!(declared("y"), (DeclKind::Var, SHORT_VAR_DECL, None, some("\"s\""), false));
    assert_eq!(declared("i"), (DeclKind::Var, RANGE_CLAUSE, None, None, false));
    let sync = tree.root().descendants().find(|n| n.kind() == TYPE_NAME).expect("a type name");
    assert_eq!(scopes.imported(sync), Some((&b"sync"[..], &b"WaitGroup"[..])));
}

#[test]
fn constant_strings() {
    let text = r#"package p

const prefix = "a" + `b`
const name = prefix + "\x63"
var variable = "v"

func f(prefix string) {
	_ = name + "d"
	_ = ("e")
	_ = prefix + "f"
	_ = variable
	_ = g()
}
"#;
    let tree = tx0_go::parse(text.as_bytes());
    let scopes = Scopes::new(&tree);
    let values: Vec<Option<String>> = tree
        .root()
        .descendants()
        .filter(|n| n.kind() == ASSIGN_STMT)
        .map(|assign| {
            let value = assign.children().last().and_then(SyntaxNode::first_child).expect("a value");
            scopes.constant_string(value).map(|v| String::from_utf8_lossy(&v).into_owned())
        })
        .collect();
    let some = |s: &str| Some(s.to_owned());
    assert_eq!(values, [some("abcd"), some("e"), None, None, None]);
}

/// On the parser's snapshot files, which cover the whole grammar: every name resolves to a
/// declaration of the same name, and a local one is declared before it is used.
#[test]
fn resolutions_are_consistent_on_the_parser_snapshots() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../lang-go/tests/snapshots");
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .expect("the snapshots of the parser")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "go"))
        .collect();
    files.sort();
    assert!(files.len() > 20);
    for path in files {
        let text = std::fs::read(&path).expect("readable");
        let tree = tx0_go::parse(&text);
        let scopes = Scopes::new(&tree);
        for name in tree.root().descendants().filter(|n| n.kind() == NAME) {
            if let Target::Decl(decl) = scopes.resolve(name) {
                let at = format!("{}:{}", path.display(), name.text_range());
                assert_eq!(decl.name.text(), name.text(), "{at}");
                assert!(decl.node.token_ids().contains(&decl.name.id().0), "{at}");
                if !decl.package_level {
                    assert!(decl.name.text_range().start <= name.text_range().start, "{at}");
                }
            }
        }
    }
}

/// The walk keeps its own stack, so nesting as deep as the input allows is fine.
#[test]
fn deep_nesting_needs_no_deep_recursion() {
    let sum = vec!["x"; 200_000].join(" + ");
    let chain = "if x > 0 {\n\t} else ".repeat(20_000);
    let text = format!("package p\n\nfunc f(x int) {{\n\t_ = {sum}\n\t{chain}{{\n\t}}\n}}\n");
    let tree = tx0_go::parse(text.as_bytes());
    let scopes = Scopes::new(&tree);
    let last = tree.root().descendants().filter(|n| n.kind() == NAME).last().expect("a name");
    assert!(matches!(scopes.resolve(last), Target::Decl(decl) if decl.kind == DeclKind::Param));
}
