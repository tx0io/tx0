//! Name resolution on annotated examples.
//!
//! A comment at the end of a line says what names on the line resolve to, as a list of
//! `name:target`, where the target is
//!
//! - a line number: the variable declared on that line,
//! - `unknown`.
//!
//! A name listed once must resolve so wherever it occurs on the line as a `NAME_REF`; a
//! name listed several times must occur that many times, and the targets apply in order.

use std::fmt::Write as _;

use tx0_java::kind::NAME_REF;
use tx0_java_rules::scope::{Scopes, Target, VarKind};
use tx0_java_rules::types::{STRING, Type, type_of};
use tx0_syntax::{SyntaxTree, TriviaClass};

fn line_of(text: &str, offset: u32) -> usize {
    text[..offset as usize].matches('\n').count() + 1
}

fn parse(text: &str) -> SyntaxTree {
    let tree = tx0_java::parse(text.as_bytes());
    assert!(tree.errors().is_empty(), "{:?}", tree.errors());
    tree
}

fn check(text: &str) {
    let tree = parse(text);
    let scopes = Scopes::new(&tree);
    let describe = |target: Target<'_>| match target {
        Target::Variable(var) => line_of(text, var.name.text_range().start).to_string(),
        Target::Unknown => "unknown".to_owned(),
    };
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
                let found: Vec<String> = tree
                    .root()
                    .descendants()
                    .filter(|n| n.kind() == NAME_REF && n.text() == name.as_bytes())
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
fn locals_and_parameters_hide_fields() {
    check(
        r"
class A {
  int x;
  int y;
  void f(int y) {
    x = y; // x:3 y:5
    int x = 1;
    x++; // x:7
    {
      int z = x + this.x; // x:7
    }
    z = 0; // z:unknown
  }
  void g() {
    y = x; // y:4 x:3
    for (int i = 0; i < y; i++) { // i:16 i:16 y:4
      x += i; // x:3 i:16
    }
    i = 1; // i:unknown
  }
}
",
    );
}

#[test]
fn locals_are_visible_from_their_declarator() {
    check(
        r"
class A {
  int a;
  void f() {
    a = 1; // a:3
    int a = 2, b = a; // a:6
    use(a, b); // a:6 b:6
  }
  void use(int p, int q) {}
}
",
    );
}

#[test]
fn lambdas_catch_resources_and_loops() {
    check(
        r"
class A {
  Object e;
  Object in;
  void f(java.util.List<String> names) throws Exception {
    names.forEach(n -> use(n)); // names:5 n:6
    names.forEach((var m) -> use(m)); // m:7
    java.util.function.BiFunction<Integer, Integer, Integer> add = (Integer p, Integer q) -> p + q; // p:8 q:8
    for (String name : names) { // names:5
      use(name); // name:9
    }
    try (var in = open(); var copy = in) { // in:12
      use(in); // in:12
    } catch (Exception e) {
      use(e, in); // e:14 in:4
    } finally {
      use(e); // e:3
    }
  }
  java.io.InputStream open() { return null; }
  void use(Object... values) {}
}
",
    );
}

#[test]
fn switch_groups_share_their_locals() {
    check(
        r"
class A {
  int k;
  void f(int code) {
    switch (code) { // code:4
      case 1:
        int k = 2;
        break;
      default:
        k = 3; // k:7
    }
    k = 4; // k:3
  }
}
",
    );
}

#[test]
fn pattern_variables_follow_the_flow() {
    check(
        r"
class A {
  String s;
  void f(Object o) {
    if (o instanceof String s && s.isEmpty()) { // s:5
      use(s); // s:5
    } else {
      use(s); // s:3
    }
    if (!(o instanceof Integer n)) {
      use(n); // n:unknown
      return;
    }
    use(n); // n:10
    boolean b = o instanceof String t ? t.isEmpty() : s.isEmpty(); // t:15 s:3
    boolean c = !(o instanceof String u) || u.isEmpty(); // u:16
    while (o instanceof Long w) { // o:4
      use(w); // w:17
      o = null; // o:4
    }
    if (o instanceof String v) {
      use(v); // v:21
    }
    use(s); // s:3
  }
  void use(Object value) {}
}
",
    );
}

#[test]
fn pattern_variables_after_statements_that_may_complete_are_unresolved() {
    check(
        r"
class A {
  String s;
  void f(Object o, int k) {
    if (!(o instanceof String s)) {
      switch (k) {
        default -> throw new IllegalStateException();
      }
    }
    use(s); // s:unknown
  }
  void g(Object o) {
    if (!(o instanceof String s)) {
      use(o);
    }
    use(s); // s:3
  }
  void use(Object value) {}
}
",
    );
}

#[test]
fn pattern_variables_after_an_if_whose_branches_leave() {
    check(
        r"
class A {
  String s;
  void bothLeave(Object o, boolean k) {
    if (!(o instanceof String s)) {
      if (k) {
        return;
      } else {
        throw new IllegalStateException();
      }
    }
    use(s); // s:5
  }
  void oneCompletes(Object o, boolean k) {
    if (!(o instanceof String s)) {
      if (k) {
        return;
      } else {
        use(o);
      }
    }
    use(s); // s:3
  }
  void noElse(Object o, boolean k) {
    if (!(o instanceof String s)) {
      if (k) return;
    }
    use(s); // s:3
  }
  void unsure(Object o, int k) {
    if (!(o instanceof String s)) {
      if (k > 0) {
        return;
      } else {
        switch (k) {
          default -> throw new IllegalStateException();
        }
      }
    }
    use(s); // s:unknown
  }
  void use(Object value) {}
}
",
    );
}

#[test]
fn pattern_variables_after_an_if_that_loops_forever() {
    check(
        r"
class A {
  String s;
  void forever(Object o) {
    if (!(o instanceof String s)) {
      while (true) {}
    }
    use(s); // s:5
  }
  void untilBreak(Object o, boolean k) {
    if (!(o instanceof String s)) {
      while ((true)) {
        if (k) break;
      }
    }
    use(s); // s:3
  }
  void noCondition(Object o) {
    if (!(o instanceof String s)) {
      for (;;) {}
    }
    use(s); // s:19
  }
  void noConditionWithInit(Object o) {
    if (!(o instanceof String s)) {
      for (int i = 0; ; i++) {}
    }
    use(s); // s:25
  }
  void condition(Object o) {
    if (!(o instanceof String s)) {
      for (int i = 0; i < 3; i++) {}
    }
    use(s); // s:3
  }
  void doForever(Object o) {
    if (!(o instanceof String s)) {
      do {} while (true);
    }
    use(s); // s:37
  }
  void doWhile(Object o, boolean k) {
    if (!(o instanceof String s)) {
      do {} while (k);
    }
    use(s); // s:3
  }
  void whileCondition(Object o, boolean k) {
    if (!(o instanceof String s)) {
      while (k) {}
    }
    use(s); // s:3
  }
  void use(Object value) {}
}
",
    );
}

#[test]
fn pattern_variables_after_a_loop_that_breaks_out() {
    check(
        r"
class A {
  String s;
  void nestedBreaks(Object o, int k) {
    while (!(o instanceof String s)) {
      for (int i = 0; i < k; i++) {
        break;
      }
      switch (k) {
        default:
          break;
      }
      inner: for (;;) {
        break inner;
      }
      Runnable r = () -> {
        while (true) break;
      };
      o = next();
    }
    use(s); // s:5
  }
  void ownBreak(Object o) {
    while (!(o instanceof String s)) {
      if (o == null) break;
      o = next();
    }
    use(s); // s:3
  }
  void labeledBreak(Object o) {
    outer: while (!(o instanceof String s)) {
      for (;;) {
        break outer;
      }
    }
    use(s); // s:3
  }
  Object next() {
    return null;
  }
  void use(Object value) {}
}
",
    );
}

#[test]
fn switch_patterns_and_case_labels() {
    check(
        r"
class A {
  enum Color { RED, GREEN }
  int RED;
  String describe(Object o, Color c) {
    switch (c) { // c:5
      case RED -> use(RED); // RED:unknown RED:4
      default -> use(GREEN); // GREEN:unknown
    }
    return switch (o) { // o:5
      case Integer i when i > 0 -> String.valueOf(i); // i:11 i:11
      case String str -> str; // str:12
      default -> null;
    };
  }
  void use(Object value) {}
}
",
    );
}

#[test]
fn classes_that_inherit_hide_what_is_around_them() {
    check(
        r"
class A {
  int size;
  int count;
  void f(int limit) {
    Runnable r = new Runnable() {
      int own;
      public void run() {
        use(limit, size, own); // limit:unknown size:unknown own:7
      }
    };
    class Local {
      void g() {
        use(limit, size); // limit:5 size:3
      }
    }
    class Sub extends Thread {
      int count;
      public void run() {
        use(limit, count); // limit:unknown count:18
      }
    }
  }
  static class Nested {
    int size;
    void h() {
      use(size, count); // size:25 count:4
    }
  }
  void use(Object... values) {}
}
",
    );
}

#[test]
fn records_enums_and_compact_constructors() {
    check(
        r"
record Range(int low, int high) {
  Range {
    if (low > high) throw new IllegalArgumentException(); // low:2 high:2
  }
  int width() {
    return high - low; // high:2 low:2
  }
}
enum Planet {
  EARTH(1.0), MARS(0.5);
  private final double mass;
  Planet(double mass) {
    this.mass = mass; // mass:13
  }
  static Planet heaviest() {
    return EARTH.mass > MARS.mass ? EARTH : MARS; // EARTH:11 MARS:11
  }
}
",
    );
}

#[test]
fn compact_constructor_parameters_are_their_own_variables() {
    let text = "record R(int a) {\n  R {\n    a = a + 1;\n  }\n  int get() {\n    return a;\n  }\n}\n";
    let tree = parse(text);
    let scopes = Scopes::new(&tree);
    let kinds: Vec<VarKind> = tree
        .root()
        .descendants()
        .filter(|n| n.kind() == NAME_REF)
        .filter_map(|n| match scopes.resolve(n) {
            Target::Variable(v) => Some(v.kind),
            Target::Unknown => None,
        })
        .collect();
    assert_eq!(kinds, [VarKind::Parameter, VarKind::Parameter, VarKind::RecordComponent]);
}

#[test]
fn types_follow_declarations_imports_and_the_package() {
    let text = r"
package app;

import java.math.BigDecimal;
import java.util.*;
import other.Thread;

class A {
  void f(String s, BigDecimal d, Thread t, java.lang.Thread u, Integer i, int[] a) {}
}
";
    let tree = parse(text);
    let scopes = Scopes::new(&tree);
    let types: Vec<Option<Type>> =
        scopes.variables().map(|v| tx0_java_rules::types::variable_type(&scopes, v)).collect();
    assert_eq!(
        types,
        [
            Some(STRING),
            Some(Type::Class("java.math.BigDecimal")),
            Some(Type::Reference),
            Some(Type::Class("java.lang.Thread")),
            Some(Type::Class("java.lang.Integer")),
            Some(Type::Array),
        ]
    );
    assert!(scopes.type_is(b"List", "java.util.List"));
    assert!(scopes.type_is(b"Helper", "app.Helper"));
    assert!(!scopes.type_is(b"Thread", "java.lang.Thread"));
    assert!(!scopes.type_is(b"A", "java.lang.A"));
    assert_eq!(scopes.package(), Some("app"));
}

#[test]
fn a_type_declared_in_the_file_hides_java_lang() {
    let tree = parse("class String {}\nclass A {\n  void f(String s) {}\n}\n");
    let scopes = Scopes::new(&tree);
    assert!(!scopes.type_is(b"String", "java.lang.String"));
    let tree = parse("package java.lang;\npublic final class String {}\n");
    let scopes = Scopes::new(&tree);
    assert!(scopes.type_is(b"String", "java.lang.String"));
}

#[test]
fn expression_types() {
    let text = r"
class A {
  long f(int i, long l, String s, Integer boxed) {
    var inferred = s;
    return 0;
  }
}
";
    let body = [
        ("i + 1", Some(Type::Int)),
        ("i + l", Some(Type::Long)),
        ("i * 2.0", Some(Type::Double)),
        ("s + i", Some(STRING)),
        ("\"a\" + 1", Some(STRING)),
        ("boxed + 1", Some(Type::Int)),
        ("i << l", Some(Type::Int)),
        ("(long) i", Some(Type::Long)),
        ("i > 0", Some(Type::Boolean)),
        ("s.trim()", Some(STRING)),
        ("s.length()", Some(Type::Int)),
        ("unknown()", None),
        ("'c'", Some(Type::Char)),
        ("1.5f", Some(Type::Float)),
        ("0x1p3f", Some(Type::Float)),
        ("null", Some(Type::Null)),
        ("inferred + 1", Some(STRING)),
    ];
    check_types(text, &body);
}

#[test]
fn types_of_operators_and_calls() {
    let text = r"
import java.math.BigInteger;

class A {
  int count;
  long f(int i, long l, float fl, double d, boolean b, byte by, String s, Integer boxed,
      Boolean flag, int[] a, Object obj, java.util.List<String> list) {
    var none = null;
    for (var item : list) {
      return 0;
    }
  }
}
";
    let body = [
        ("a.length", Some(Type::Int)),
        ("s.length", None),
        ("count", Some(Type::Int)),
        ("a[0]", None),
        ("-by", Some(Type::Int)),
        ("~l", Some(Type::Long)),
        ("+boxed", Some(Type::Int)),
        ("-s", None),
        ("!b", Some(Type::Boolean)),
        ("++i", Some(Type::Int)),
        ("i--", Some(Type::Int)),
        ("i = 2", Some(Type::Int)),
        ("b ? i : 1", Some(Type::Int)),
        ("b ? i : l", None),
        ("b ? i : obj.get()", None),
        ("obj instanceof String", Some(Type::Boolean)),
        ("A.class", Some(Type::Reference)),
        ("this", Some(Type::Reference)),
        ("new int[3]", Some(Type::Array)),
        ("new String()", Some(STRING)),
        ("new BigInteger(s)", Some(Type::Class("java.math.BigInteger"))),
        ("new java.util.ArrayList<String>()", Some(Type::Reference)),
        ("(java.lang.Long) obj", Some(Type::Class("java.lang.Long"))),
        ("(int[]) obj", Some(Type::Array)),
        ("b & flag", Some(Type::Boolean)),
        ("i & 3", Some(Type::Int)),
        ("s - 1", None),
        ("fl * i", Some(Type::Float)),
        ("d + fl", Some(Type::Double)),
        ("fl << 1", None),
        ("by >> 1", Some(Type::Int)),
        ("1L", Some(Type::Long)),
        ("1.0", Some(Type::Double)),
        ("true", Some(Type::Boolean)),
        ("String.valueOf(i)", Some(STRING)),
        ("java.lang.String.join(s, s)", Some(STRING)),
        ("String.CASE_INSENSITIVE_ORDER.compare(s, s)", None),
        ("String.chars(s)", None),
        ("obj.x.valueOf(i)", None),
        ("s.trim().x.valueOf(i)", None),
        ("s.charAt(0)", Some(Type::Char)),
        ("s.isEmpty()", Some(Type::Boolean)),
        ("s.indexOf(s)", Some(Type::Int)),
        ("s.chars()", None),
        ("obj.toString()", Some(STRING)),
        ("obj.hashCode()", Some(Type::Int)),
        ("obj.equals(s)", None),
        ("toString()", None),
        ("none", None),
        ("item", None),
    ];
    check_types(text, &body);
}

#[test]
fn types_of_long_chains_are_not_followed() {
    let text = "class A {\n  void f(int i) {\n    return 0;\n  }\n}\n";
    let short = vec!["i"; 30].join(" + ");
    let long = vec!["i"; 80].join(" + ");
    check_types(text, &[(short.as_str(), Some(Type::Int)), (long.as_str(), None)]);
    let mut vars = String::new();
    for n in 1..40 {
        let _ = writeln!(vars, "var v{n} = v{};", n - 1);
    }
    let text = format!("class A {{\n  void f(int v0) {{\n{vars}    return 0;\n  }}\n}}\n");
    check_types(&text, &[("v10", Some(Type::Int)), ("v39", None)]);
}

#[test]
fn type_classifications() {
    let all = [
        Type::Boolean,
        Type::Byte,
        Type::Short,
        Type::Char,
        Type::Int,
        Type::Long,
        Type::Float,
        Type::Double,
        STRING,
        Type::Class("java.lang.Integer"),
        Type::Reference,
        Type::Array,
        Type::Null,
    ];
    let pick = |f: fn(Type) -> bool| -> Vec<Type> { all.iter().copied().filter(|t| f(*t)).collect() };
    assert_eq!(pick(Type::is_numeric), all[1..8]);
    assert_eq!(pick(Type::is_int_like), all[1..5]);
    assert_eq!(pick(Type::is_floating), all[6..8]);
    assert_eq!(pick(Type::is_boxed), [Type::Class("java.lang.Integer")]);
    assert_eq!(pick(Type::is_reference), all[8..]);
}

/// Checks the type of each expression put in place of `return 0;` in `text`.
fn check_types(text: &str, cases: &[(&str, Option<Type>)]) {
    for (expr, expected) in cases {
        let source = text.replace("return 0;", &format!("Object o = {expr};"));
        let tree = parse(&source);
        let scopes = Scopes::new(&tree);
        let start = u32::try_from(source.rfind(expr).expect("the expression is in the text")).unwrap();
        let end = start + u32::try_from(expr.len()).unwrap();
        let node = tree
            .root()
            .descendants()
            .find(|n| n.text_range().start == start && n.text_range().end == end)
            .expect("a node covers the expression");
        assert_eq!(type_of(&scopes, node), *expected, "{expr}");
    }
}

/// On every input of the parser's snapshot tests, each reference of a variable resolves
/// back to it.
#[test]
fn resolution_is_consistent_on_the_parser_snapshots() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../lang-java/tests/snapshots");
    let mut inputs: Vec<_> = std::fs::read_dir(&dir)
        .expect("read the snapshot directory")
        .map(|entry| entry.expect("read a snapshot entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "java"))
        .collect();
    inputs.sort();
    assert!(!inputs.is_empty());
    for input in inputs {
        let name = input.file_name().unwrap().to_string_lossy().into_owned();
        let text = std::fs::read(&input).expect("read a snapshot input");
        let tree = tx0_java::parse(&text);
        let scopes = Scopes::new(&tree);
        for var in scopes.variables() {
            for reference in scopes.references(var) {
                assert_eq!(scopes.resolve_token(reference), Target::Variable(var), "{name}");
            }
            let _ = tx0_java_rules::types::variable_type(&scopes, var);
        }
    }
}
