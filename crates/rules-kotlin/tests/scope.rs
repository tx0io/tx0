//! Name resolution: which declaration each name refers to, and where variables are read and
//! written.

use tx0_kotlin::kind::NAME_REF;
use tx0_kotlin_rules::scope::{Scopes, VarKind};

type Resolved = (String, Option<(VarKind, usize)>);

/// For each `NAME_REF` in order: its text, and the kind and line of the declaration it
/// refers to, if any.
fn resolved(text: &str) -> Vec<Resolved> {
    let tree = tx0_kotlin::parse(text.as_bytes());
    assert!(tree.errors().is_empty(), "{:?}", tree.errors());
    let scopes = Scopes::of_tree(&tree);
    let line = |offset: u32| text[..offset as usize].matches('\n').count() + 1;
    tree.root()
        .descendants()
        .filter(|n| n.kind() == NAME_REF)
        .map(|n| {
            let target = scopes.var_of(n).map(|v| (v.kind, line(scopes.node(v.decl).text_range().start)));
            (String::from_utf8_lossy(n.text()).into_owned(), target)
        })
        .collect()
}

fn to(name: &str, kind: VarKind, line: usize) -> Resolved {
    (name.to_owned(), Some((kind, line)))
}

fn none(name: &str) -> Resolved {
    (name.to_owned(), None)
}

#[test]
fn locals_parameters_and_shadowing() {
    let text = "\
fun f(a: Int): Int {
    val b = a
    run {
        val a = b
        println(a + it)
    }
    return a + c
}
";
    assert_eq!(
        resolved(text),
        [
            to("a", VarKind::Param, 1),
            none("run"),
            to("b", VarKind::Local, 2),
            none("println"),
            to("a", VarKind::Local, 4),
            to("it", VarKind::ImplicitIt, 3),
            to("a", VarKind::Param, 1),
            none("c"),
        ]
    );
}

#[test]
fn locals_are_visible_from_their_declaration_on() {
    let text = "\
fun f() {
    val x = y
    val y = 1
    val z = y
}
";
    assert_eq!(resolved(text), [none("y"), to("y", VarKind::Local, 3)]);
}

#[test]
fn members_are_visible_throughout_their_class_and_constructor_parameters_in_initializers() {
    let text = "\
class A(val p: Int, q: Int) {
    fun f() = g() + p + r + this.r
    fun g() = q
    private val r = q
}
";
    let found = resolved(text);
    assert_eq!(
        found,
        [
            to("g", VarKind::Function, 3),
            to("p", VarKind::Property, 1),
            to("r", VarKind::Property, 4),
            none("q"),
            to("q", VarKind::ConstructorParam, 1),
        ]
    );
}

#[test]
fn calls_prefer_functions_and_other_names_prefer_variables() {
    let text = "\
fun size() = 1
fun f(size: Int, block: () -> Unit) {
    size()
    println(size)
    block()
}
";
    assert_eq!(
        resolved(text),
        [
            to("size", VarKind::Function, 1),
            none("println"),
            to("size", VarKind::Param, 2),
            to("block", VarKind::Param, 2)
        ]
    );
}

#[test]
fn loops_catches_lambdas_and_destructuring() {
    let text = "\
fun f(items: List<Pair<Int, Int>>) {
    for ((a, b) in items) println(a + b)
    items.forEach { (x, _) -> x }
    try { } catch (e: Exception) { e }
    when (val s = items.size) { 0 -> s }
}
";
    assert_eq!(
        resolved(text),
        [
            to("items", VarKind::Param, 1),
            none("println"),
            to("a", VarKind::LoopVar, 2),
            to("b", VarKind::LoopVar, 2),
            to("items", VarKind::Param, 1),
            to("x", VarKind::LambdaParam, 3),
            to("e", VarKind::CatchParam, 4),
            to("items", VarKind::Param, 1),
            to("s", VarKind::Local, 5),
        ]
    );
}

#[test]
fn reads_and_writes_are_recorded() {
    let text = "\
fun f() {
    var n = 0
    n = n + 1
    n += 2
    n++
    println(n)
}
";
    let tree = tx0_kotlin::parse(text.as_bytes());
    let scopes = Scopes::of_tree(&tree);
    let n = scopes.vars().find(|v| v.name == "n").expect("n is declared");
    assert!(n.mutable);
    assert_eq!(n.writes.len(), 3);
    // `n + 1`, the compound assignment, the increment and the argument.
    assert_eq!(n.reads.len(), 4);
}

#[test]
fn any_input_resolves_without_panicking() {
    for text in ["fun f( {", "class A { val x = y; fun ", "val (a, b = ", "{ x -> x.", "for (", "when (val"] {
        let tree = tx0_kotlin::parse(text.as_bytes());
        let scopes = Scopes::of_tree(&tree);
        let _ = scopes.vars().count();
    }
}
