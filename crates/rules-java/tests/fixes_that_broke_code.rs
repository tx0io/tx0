//! Fixes that broke code in real projects. Where the rewrite would change what the code does
//! or stop it compiling, the fix is unsafe or not offered; where it keeps the behaviour, it
//! stays safe.

use tx0_diagnostics::Applicability;
use tx0_java_rules::{pack_with, rules};
use tx0_rule::testing::{Setup, run_as};

/// The applicabilities of the fixes `name` offers on `text`, in a project that compiles
/// for `release` if one is given.
fn applicabilities(name: &str, release: Option<&str>, text: &str) -> Vec<Applicability> {
    let rule = rules().into_iter().find(|r| r.info().id == format!("tx0/java:{name}")).expect("rule exists");
    let setup = Setup { path: "A.java", project: release, ..Setup::default() };
    let report = run_as(&pack_with(Vec::new()), rule.as_ref(), text, &setup);
    report.findings.iter().filter_map(|f| f.fix.as_ref().map(|fix| fix.applicability)).collect()
}

fn not_safe(name: &str, release: Option<&str>, text: &str) {
    let found = applicabilities(name, release, text);
    assert!(!found.contains(&Applicability::Safe), "{name}: {found:?}");
}

#[test]
fn value_of_in_an_append_overload() {
    // Without `String.valueOf`, `append(v)` calls `append(int)` itself.
    let text = "class B {\n  B append(String s) {\n    return this;\n  }\n\n  B append(int v) {\n    return append(String.valueOf(v));\n  }\n}\n";
    assert_eq!(applicabilities("value-of-in-concatenation", None, text), [Applicability::Unsafe]);
    // In a concatenation the conversion is the same with or without it.
    let text = "class B {\n  String f(int v) {\n    return \"n\" + String.valueOf(v);\n  }\n}\n";
    assert_eq!(applicabilities("value-of-in-concatenation", None, text), [Applicability::Safe]);
}

#[test]
fn explicit_array_initializer_of_a_generic_or_wider_array() {
    // `{a}` for an `Iterable<String>[]` is a generic array creation, which does not compile;
    // `{1}` for an `Object[]` creates an `Object[]` where `new Number[]` made a `Number[]`.
    not_safe(
        "explicit-array-initializer",
        None,
        "class A {\n  Iterable<String>[] a = new Iterable[] {null};\n}\n",
    );
    not_safe("explicit-array-initializer", None, "class A {\n  Object[] b = new Number[] {1};\n}\n");
    // The same type on both sides is the same array.
    let same = "class A {\n  int[] c = new int[] {1};\n}\n";
    assert_eq!(applicabilities("explicit-array-initializer", None, same), [Applicability::Safe]);
}

#[test]
fn diamond_and_list_sort_below_their_java_version() {
    let diamond = "import java.util.ArrayList;\nimport java.util.List;\n\nclass A {\n  List<String> a = new ArrayList<String>();\n}\n";
    not_safe("diamond", Some("5"), diamond);
    let sort = "import java.util.Collections;\nimport java.util.List;\n\nclass A {\n  void f(List<String> a) {\n    Collections.sort(a);\n  }\n}\n";
    not_safe("static-list-sort", Some("5"), sort);
}

#[test]
fn public_jupiter_test_on_an_override() {
    // The method overrides a public one; without `public` it does not compile.
    let text = "import org.junit.jupiter.api.Test;\n\nclass ChildTest extends BaseTest {\n  @Override\n  @Test\n  public void runs() {\n  }\n}\n";
    not_safe("public-jupiter-test", None, text);
    // A test class without supertypes overrides nothing.
    let text =
        "import org.junit.jupiter.api.Test;\n\nclass ChildTest {\n  @Test\n  public void runs() {\n  }\n}\n";
    assert_eq!(applicabilities("public-jupiter-test", None, text), [Applicability::Safe]);
}
