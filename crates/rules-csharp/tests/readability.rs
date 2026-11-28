mod common;

use common::{example, example_where_comments_matter};

#[test]
fn if_return_bool() {
    example(
        "if-return-bool",
        r#"
class Rules
{
    bool Allowed(int age)
    {
        if (age >= 18) // want "this `if` returns `true` or `false` by its condition"
        {
            return true;
        }
        return false;
    }

    bool Same(int age)
    {
        if (age > 0)
        {
            return true;
        }
        return true;
    }
}
"#,
    );
}
#[test]
fn conditional_null_fallback() {
    example(
        "conditional-null-fallback",
        r#"
class Names
{
    string Pick(string name, string fallback) => name != null ? name : fallback; // want "this falls back when `name` is null, which `??` says directly"

    string Other(string name, string fallback) => name != null ? fallback : name;
}
"#,
    );
}
#[test]
fn redundant_to_string() {
    example(
        "redundant-to-string",
        r#"
class Labels
{
    string Show(string name, int count) => name.ToString() + count.ToString(); // want "`ToString()` is called on a string"
}
"#,
    );
}
#[test]
fn return_of_fresh_local() {
    example(
        "return-of-fresh-local",
        r#"
class Prices
{
    decimal Total(decimal net)
    {
        var total = net * 1.19m; // want "`total` is returned right after it is declared"
        return total;
    }
}
"#,
    );
}
#[test]
fn switch_without_default() {
    example(
        "switch-without-default",
        r#"
class Days
{
    string Name(int day)
    {
        switch (day) // want "this `switch` has no `default` section"
        {
            case 0:
                return "Sunday";
            case 1:
                return "Monday";
        }
        switch (day)
        {
            case 0:
                return "zero";
            default:
                return "other";
        }
    }
}
"#,
    );
}
#[test]
fn small_switch() {
    example(
        "small-switch",
        r#"
class Toggle
{
    void Set(int mode)
    {
        switch (mode) // want "this `switch` has only 2 section(s)"
        {
            case 0:
                Off();
                break;
            default:
                On();
                break;
        }
    }

    void Off() { }

    void On() { }
}
"#,
    );
}
#[test]
fn region_directive() {
    example_where_comments_matter(
        "region-directive",
        r#"
class Big
{
    #region Helpers // want "code is folded away with `#region`"
    void Help() { }
    #endregion
}
"#,
    );
}
#[test]
fn commented_out_code() {
    example_where_comments_matter(
        "commented-out-code",
        r#"
class Job
{
    void Run()
    {
        // Start(); // want "this comment holds code that was switched off"
        // Stop();
        Work();
        // Work is done here, by the worker.
    }

    void Work() { }
}
"#,
    );
}
#[test]
fn duplicated_string_literal() {
    example(
        "duplicated-string-literal",
        r#"
class Headers
{
    void Set(System.Collections.Generic.Dictionary<string, string> h)
    {
        h["x"] = "application/json"; // want ""application/json" appears 4 times in this file"
        h["y"] = "application/json";
        h["z"] = "application/json";
        h["w"] = "application/json";
        h["v"] = "text/plain";
    }
}
"#,
    );
}
#[test]
fn long_lambda() {
    example(
        "long-lambda",
        r"
class Small
{
    void Run(System.Action a) { }

    void Go() => Run(() => Run(null));
}
",
    );
}
#[test]
fn many_methods() {
    example(
        "many-methods",
        r"
class Few
{
    void A() { }

    void B() { }
}
",
    );
}
#[test]
fn null_or_empty_written_out() {
    example(
        "null-or-empty-written-out",
        r#"
class Input
{
    bool Missing(string s) => s == null || s == ""; // want "`s` is tested for null and empty by hand"

    bool Present(string s) => s != null && s.Length != 0; // want "`s` is tested for null and empty by hand"

    bool Other(string s, string t) => s == null || t == "";
}
"#,
    );
}
#[test]
fn negated_comparison() {
    example(
        "negated-comparison",
        r#"
class Compare
{
    bool Differ(int a, int b) => !(a == b); // want "`!(a == b)` can use `!=` instead of negating"

    bool NotLess(int a, int b) => !(a < b); // want "`!(a < b)` can use `>=` instead of negating"

    bool Float(double a, double b) => !(a < b);
}
"#,
    );
}
#[test]
fn else_after_return() {
    example(
        "else-after-return",
        r#"
class Flow
{
    int Sign(int x)
    {
        if (x < 0)
        {
            return -1;
        }
        else // want "this `else` follows a branch that always leaves"
        {
            return 1;
        }
    }
}
"#,
    );
}
#[test]
fn local_shadows_field() {
    example(
        "local-shadows-field",
        r#"
class Counter
{
    private int count;

    void Add()
    {
        int count = 1; // want "the local `count` hides the field of the same name"
        this.count += count;
    }
}
"#,
    );
}
#[test]
fn sealed_type_protected_member() {
    example(
        "sealed-type-protected-member",
        r#"
sealed class Leaf
{
    protected void Grow() { } // want "`Grow` is protected in the sealed class `Leaf`"

    private void Fall() { }
}
"#,
    );
}
