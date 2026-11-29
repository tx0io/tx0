mod common;
mod fixes;

use common::{example, example_at};
use fixes::fixed;
use tx0_config::Effective;
use tx0_diagnostics::Applicability;
use tx0_diagnostics::suppress::Date;
use tx0_go_rules::{pack_with, rules};

#[test]
fn misplaced_build_constraint() {
    example(
        "misplaced-build-constraint",
        r#"//go:build linux

package p

//go:build windows // want "this build constraint follows the package clause"

// +build darwin // want "this build constraint follows the package clause"

// The comment //go:build in prose is fine.
func f() {}
"#,
    );
}

#[test]
fn spaced_directive() {
    example(
        "spaced-directive",
        r#"package p

// go:generate stringer -type=Kind // want "`go:generate` is not a directive here"
type Kind int

//go:generate stringer -type=Mode
type Mode int

// go:noinline // want "`go:noinline` is not a directive here"
func f() {}

// go:something else is prose
func g() {}

// The runtime treats these as unsafe points.
//
// go:nosplit functions are similar, since they have no stack check.
func h() {}
"#,
    );
    let text = "package p\n\n// go:noinline\nfunc f() {}\n";
    let after = "package p\n\n//go:noinline\nfunc f() {}\n";
    assert_eq!(fixed("spaced-directive", text), (after.to_owned(), vec![Applicability::Unsafe]));
}

/// The messages of `rule` on a file at `path`.
fn messages(rule: &str, path: &str, text: &str) -> Vec<String> {
    let rule = rules().into_iter().find(|r| r.info().id == format!("tx0/go:{rule}")).expect("rule exists");
    let info = rule.info();
    let effective = Effective {
        rule: info.id.clone(),
        level: info.level,
        params: info.params.iter().map(|p| (p.name.clone(), p.default.clone())).collect(),
        because: Vec::new(),
    };
    let today = Date { year: 2026, month: 1, day: 1 };
    let report =
        tx0_rule::check_file(&pack_with(Vec::new()), &[(rule.as_ref(), &effective)], path, text, today);
    report.findings.into_iter().map(|f| f.message).collect()
}

#[test]
fn malformed_test_name() {
    let text = r#"package p

import "testing"

func Testparse(t *testing.T) {}

func TestParse(t *testing.T) {}

func Benchmarkload(b *testing.B) {}

func Test_load(t *testing.T) {}

func Testify(x int) {}
"#;
    assert_eq!(
        messages("malformed-test-name", "p/parse_test.go", text),
        [
            "`go test` does not run `Testparse`, because `Test` is followed by a lower-case letter",
            "`go test` does not run `Benchmarkload`, because `Benchmark` is followed by a lower-case letter",
        ]
    );
    assert!(messages("malformed-test-name", "p/parse.go", text).is_empty());
}

#[test]
fn malformed_test_name_example() {
    example_at(
        "malformed-test-name",
        "p/parse_test.go",
        r#"package p

import "testing"

func Testparse(t *testing.T) {} // want "`go test` does not run `Testparse`"

func TestParse(t *testing.T) {}

func Test_load(t *testing.T) {}
"#,
    );
}
