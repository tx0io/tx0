use tx0_metrics::{FileMeasures, Function, SEPARATOR, Totals, cache, measure};

fn go(text: &str) -> FileMeasures {
    let pack = tx0_go_rules::pack();
    measure(&(pack.parse)(text.as_bytes()), &pack.symbol)
}

fn python(text: &str) -> FileMeasures {
    let pack = tx0_python_rules::pack();
    measure(&(pack.parse)(text.as_bytes()), &pack.symbol)
}

fn java(text: &str) -> FileMeasures {
    let pack = tx0_java_rules::pack();
    measure(&(pack.parse)(text.as_bytes()), &pack.symbol)
}

fn typescript(text: &str) -> FileMeasures {
    let pack = tx0_ts_rules::pack(tx0_ts::Dialect::TYPESCRIPT);
    measure(&(pack.parse)(text.as_bytes()), &pack.symbol)
}

fn c(text: &str) -> FileMeasures {
    let pack = tx0_c_rules::pack();
    measure(&(pack.parse)(text.as_bytes()), &pack.symbol)
}

fn php(text: &str) -> FileMeasures {
    let pack = tx0_php_rules::pack();
    measure(&(pack.parse)(text.as_bytes()), &pack.symbol)
}

fn rust(text: &str) -> FileMeasures {
    let pack = tx0_rust_rules::pack();
    measure(&(pack.parse)(text.as_bytes()), &pack.symbol)
}

fn csharp(text: &str) -> FileMeasures {
    let pack = tx0_csharp_rules::pack();
    measure(&(pack.parse)(text.as_bytes()), &pack.symbol)
}

fn kotlin(text: &str) -> FileMeasures {
    let pack = tx0_kotlin_rules::pack();
    measure(&(pack.parse)(text.as_bytes()), &pack.symbol)
}

fn summary(f: &Function) -> (&str, u32, u32, u32, u32, u32) {
    (f.name.as_str(), f.line, f.length, f.params, f.complexity, f.nesting)
}

#[test]
fn lines_of_code_and_comments_are_counted() {
    let m = go("// Package p.\npackage p\n\n/* a\n   b */\nvar x = `one\ntwo` // trailing\n");
    assert_eq!(m.metrics.lines, 7);
    assert_eq!(m.metrics.code, 3, "package, and the two lines of the raw string");
    assert_eq!(m.metrics.comments, 4);
    assert_eq!(go("").metrics.lines, 0);
    assert_eq!(go("package p").metrics.lines, 1);
}

#[test]
fn go_functions_have_complexity_nesting_length_and_parameters() {
    let m = go("package p

func (s *S) F(a, b int, c string) (int, error) {
	if a > 0 && b < 0 {
		for i := 0; i < a; i++ {
			if i == b {
				return 1, nil
			}
		}
	} else if c == \"\" {
	}
	switch a {
	case 1:
	case 2:
	default:
	}
	f := func(x int) {
		if x > 0 {
		}
	}
	_ = f
	return 0, nil
}

func G() {}
");
    let functions: Vec<_> = m.metrics.functions.iter().map(summary).collect();
    // Decisions: if, &&, for, if, else if, two cases, the if in the literal: complexity 9.
    // Weights: if 1, && 1, for 2, inner if 3, else if 1, cases 1 + 1, literal's if 2.
    assert_eq!(functions, [("S.F", 3, 21, 3, 9, 12), ("G", 25, 1, 0, 1, 0)]);
    assert_eq!(m.metrics.complexity, 10);
    assert_eq!(m.metrics.nesting, 12);
}

#[test]
fn python_counts_elif_comprehensions_lambdas_and_boolean_operators() {
    let m = python(
        "def f(self, a, *args, b=1, **kw):
    if a and b:
        pass
    elif a:
        pass
    g = lambda x, y: x if y else 0
    match a:
        case 1:
            pass
    return [x for x in a if x]

def h(a, /, *, b):
    return a
",
    );
    let functions: Vec<_> = m.metrics.functions.iter().map(summary).collect();
    // if, and, elif, the conditional in the lambda, case, comprehension for and if.
    assert_eq!(functions[0].4, 8);
    assert_eq!(functions[0].3, 5);
    assert_eq!((functions[1].0, functions[1].3, functions[1].4), ("h", 2, 1));
}

#[test]
fn java_counts_cases_without_default_and_lambdas_inside_methods() {
    let m = java(
        "class A {
  A(int a) {}
  void f(int a, String b) {
    if (a > 0 || b == null) {} else if (a < 0) {}
    switch (a) { case 1 -> {} default -> {} }
    Runnable r = () -> { if (a > 1) {} };
    try {} catch (Exception e) {}
    int x = a > 0 ? 1 : 2;
  }
}",
    );
    let functions: Vec<_> = m.metrics.functions.iter().map(summary).collect();
    assert_eq!(functions.len(), 2);
    assert_eq!(functions[0], ("A.A", 2, 1, 1, 1, 0));
    // if, ||, else if, case, the lambda's if, catch, conditional.
    assert_eq!((functions[1].0, functions[1].3, functions[1].4), ("A.f", 2, 8));
}

/// A chain of calls is no nesting, however long; inside a loop and a condition it adds
/// nothing either. What makes a function score high is decisions inside decisions and the
/// short circuit operators, each of which counts one.
#[test]
fn chains_of_calls_add_no_nesting() {
    let m = java(
        "class A {
  void f(StringBuilder r, java.util.List<String> lines) {
    r.append(1)
      .append(2)
      .append(3)
      .append(4)
      .append(5)
      .append(6);
  }
  void g(StringBuilder r, java.util.List<String> lines) {
    for (String line : lines) {
      if (line.isEmpty()) {
        r.append(1).append(2).append(3).append(4).append(5).append(6);
      }
    }
  }
}",
    );
    let functions: Vec<_> = m.metrics.functions.iter().map(|f| (f.name.as_str(), f.nesting)).collect();
    // for 1, the if inside it 1 + 1.
    assert_eq!(functions, [("A.f", 0), ("A.g", 3)]);
}

#[test]
fn typescript_names_bound_arrow_functions_and_folds_callbacks() {
    let m = typescript(
        "function f(a: number, b?: string) {
  if (a && b) {} else if (b) {}
  [1].map(x => x ?? 1);
}
const g = (x, y) => x ? y : 0;
class C { m(a) { return a ? 1 : 2; } p = () => 1; }
describe(() => { it(() => { if (1) {} }); });
",
    );
    let names: Vec<_> =
        m.metrics.functions.iter().map(|f| (f.name.as_str(), f.params, f.complexity)).collect();
    assert_eq!(names[0], ("f", 2, 5));
    assert_eq!(names[1], ("g", 2, 2));
    assert_eq!(names[2], ("C.m", 1, 2));
    assert_eq!(names[3], ("C.p", 0, 1));
    assert_eq!(names[4].2, 2, "the callback inside the top-level callback counts toward it");
    assert_eq!(names.len(), 5);
}

#[test]
fn c_parameters_leave_out_void() {
    let m = c("#include <x.h>
int f(int a, char *b) { if (a && b) { } switch (a) { case 1: break; default: break; } return a ? 1 : 0; }
int g(void) { return 0; }
");
    let functions: Vec<_> =
        m.metrics.functions.iter().map(|f| (f.name.as_str(), f.params, f.complexity)).collect();
    assert_eq!(functions, [("f", 2, 5), ("g", 0, 1)]);
}

#[test]
fn php_counts_elseif_match_arms_and_closures_inside_methods() {
    let m = php("<?php
use A\\B;

class C {
    public function m($a, $b = 1) {
        if ($a && $b) {
        } elseif ($b) {
        } else if ($a) {
        }
        $f = function ($x) use ($a) { return $x ?: $a; };
        return match ($a) { 1 => 'one', default => 'other' };
    }
}
");
    let functions: Vec<_> = m.metrics.functions.iter().map(summary).collect();
    assert_eq!(functions, [("C.m", 5, 8, 2, 7, 8)]);
}

#[test]
fn rust_counts_match_arms_without_the_catch_all_and_empty_closure_lists() {
    let m = rust(
        "use std::fmt;

impl S {
    fn f<F: Fn(u8)>(&self, a: u8, b: bool) -> u8 {
        if a > 0 || b {
        } else if b {
        }
        let g = || a;
        match a {
            1 => 1,
            _ => g(),
        }
    }
}
",
    );
    let functions: Vec<_> = m.metrics.functions.iter().map(summary).collect();
    assert_eq!(functions, [("S::f", 4, 10, 2, 5, 4)]);
}

#[test]
fn csharp_counts_cases_and_arms_without_the_default_and_lambdas_inside_methods() {
    let m = csharp(
        "using System;

class C {
    int M(int a, string b) {
        if (a > 0 && b != null) {
        } else if (b == null) {
        }
        switch (a) { case 1: break; default: break; }
        Func<int, int> f = x => x ?? 0;
        return a switch { 1 => 1, _ => 2 };
    }
}
",
    );
    let functions: Vec<_> = m.metrics.functions.iter().map(summary).collect();
    assert_eq!(functions, [("C.M", 4, 8, 2, 7, 7)]);
}

#[test]
fn kotlin_counts_when_entries_without_else_and_lambdas_inside_functions() {
    let m = kotlin(
        "package p

import a.b

class C {
    fun f(a: Int, b: String?): Int {
        if (a > 0 && b != null) {
        } else if (b == null) {
        }
        val g = { x: Int -> x + (b?.length ?: 0) }
        return when (a) {
            1 -> 1
            else -> g(a)
        }
    }
}
",
    );
    let functions: Vec<_> = m.metrics.functions.iter().map(summary).collect();
    assert_eq!(functions, [("C.f", 6, 10, 2, 6, 5)]);
}

#[test]
fn token_streams_normalize_literals_and_leave_out_imports() {
    let a = go("package p\n\nimport \"fmt\"\n\nfunc f() { fmt.Println(1, \"a\") }\n");
    let b = go("package q\n\nimport \"os\"\n\nfunc f() { fmt.Println(2, \"b\") }\n");
    let c = go("package q\n\nfunc f() { fmt.Printf(2, \"b\") }\n");
    assert_eq!(a.tokens.hashes, b.tokens.hashes);
    assert_ne!(a.tokens.hashes, c.tokens.hashes);
    assert_eq!(a.tokens.lines.len(), a.tokens.hashes.len());
    assert_eq!(a.tokens.lines[0], 5);
    let py = python("x = 1\nimport os\ny = 2\n");
    assert_eq!(py.tokens.hashes.len(), 7, "no layout tokens: {:?}", py.tokens);
    assert_eq!(py.tokens.hashes[3], SEPARATOR);
    assert_eq!(py.tokens.lines, [1, 1, 1, 2, 3, 3, 3]);
}

#[test]
fn measures_survive_the_cache_encoding() {
    let m = go("package p\n\nfunc F(a int) int {\n\tif a > 0 {\n\t\treturn 1\n\t}\n\treturn 0\n}\n");
    let metrics = cache::decode_metrics(&cache::encode_metrics(&m.metrics)).unwrap();
    assert_eq!(metrics, m.metrics);
    let tokens = cache::decode_tokens(&cache::encode_tokens(&m.tokens)).unwrap();
    assert_eq!(tokens, m.tokens);
    let bytes = cache::encode_metrics(&m.metrics);
    for end in 0..bytes.len() {
        assert_eq!(cache::decode_metrics(&bytes[..end]), None, "cut at {end}");
    }
    let mut longer = bytes.clone();
    longer.push(0);
    assert_eq!(cache::decode_metrics(&longer), None);
}

#[test]
fn totals_add_up_files() {
    let mut totals = Totals::default();
    totals.add(&go("package p\nfunc F(a, b, c int) { if a > b {} }\n").metrics);
    totals.add(&go("package p\nfunc G() {}\n").metrics);
    assert_eq!((totals.files, totals.lines, totals.functions, totals.complexity), (2, 4, 2, 3));
    assert_eq!((totals.max_complexity, totals.max_params), (2, 3));
}
