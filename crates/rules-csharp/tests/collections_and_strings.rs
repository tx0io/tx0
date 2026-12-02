mod common;

use common::example;

#[test]
fn filter_before_terminal() {
    example(
        "filter-before-terminal",
        r#"
using System.Linq;

class Users
{
    bool Admin(string[] roles) => roles.Where(r => r == "admin").Any(); // want "`Where(...).Any()` can pass the condition to `Any`"

    bool Direct(string[] roles) => roles.Any(r => r == "admin");
}
"#,
    );
}
#[test]
fn count_method_on_collection() {
    example(
        "count-method-on-collection",
        r#"
using System.Collections.Generic;
using System.Linq;

class Basket
{
    int Size(List<int> items, IEnumerable<int> stream) => items.Count() + stream.Count(); // want "`Count()` on a `List<int>`; the `Count` property gives the size directly"
}
"#,
    );
}
#[test]
fn linq_on_indexable() {
    example(
        "linq-on-indexable",
        r#"
using System.Collections.Generic;
using System.Linq;

class Queue
{
    int Head(List<int> items) => items.First(); // want "`First` on a `List<int>`, which an index reaches directly"

    int Head(IEnumerable<int> items) => items.First();
}
"#,
    );
}
#[test]
fn identity_select() {
    example(
        "identity-select",
        r#"
using System.Collections.Generic;
using System.Linq;

class Names
{
    IEnumerable<string> All(IEnumerable<string> names) => names.Select(n => n); // want "this `Select` returns each element unchanged"

    IEnumerable<string> Upper(IEnumerable<string> names) => names.Select(n => n.ToUpper());
}
"#,
    );
}
#[test]
fn type_filter_then_cast() {
    example(
        "type-filter-then-cast",
        r#"
using System.Collections.Generic;
using System.Linq;

class Controls
{
    IEnumerable<string> Texts(IEnumerable<object> items) => items.Where(i => i is string).Cast<string>(); // want "`Where(x => x is T).Cast<T>()` is `OfType<T>()`"
}
"#,
    );
}
#[test]
fn sort_then_reverse() {
    example(
        "sort-then-reverse",
        r#"
using System.Collections.Generic;
using System.Linq;

class Scores
{
    IEnumerable<int> Best(IEnumerable<int> scores) => scores.OrderBy(s => s).Reverse(); // want "the sorted sequence is reversed afterwards"
}
"#,
    );
}
#[test]
fn materialized_to_count() {
    example(
        "materialized-to-count",
        r#"
using System.Collections.Generic;
using System.Linq;

class Orders
{
    int Open(IEnumerable<int> orders) => orders.Where(o => o > 0).ToList().Count; // want "the sequence is copied by `ToList` only to be counted"

    int Direct(IEnumerable<int> orders) => orders.Count(o => o > 0);
}
"#,
    );
}
#[test]
fn check_then_add() {
    example(
        "check-then-add",
        r#"
using System.Collections.Generic;

class Seen
{
    void Mark(HashSet<string> seen, string name)
    {
        if (!seen.Contains(name)) // want "the collection is searched twice; the result of `Add` does both"
        {
            seen.Add(name);
        }
    }
}
"#,
    );
}
#[test]
fn keys_contains() {
    example(
        "keys-contains",
        r#"
using System.Collections.Generic;

class Lookup
{
    bool Has(Dictionary<string, int> map, string key) => map.Keys.Contains(key); // want "this lookup reads better as `ContainsKey`"
}
"#,
    );
}
#[test]
fn single_character_string_argument() {
    example(
        "single-character-string-argument",
        r#"
class Paths
{
    int Dot(string name) => name.IndexOf("."); // want "`IndexOf` is given a one-character string where a `char` would do"

    int Ext(string name) => name.IndexOf(".cs");
}
"#,
    );
}
#[test]
fn append_of_to_string() {
    example(
        "append-of-to-string",
        r#"
using System.Text;

class Report
{
    string Build(int count)
    {
        var sb = new StringBuilder();
        sb.Append(count.ToString()); // want "`ToString()` makes a string that `Append` does not need"
        sb.Append(count);
        return sb.ToString();
    }
}
"#,
    );
}
#[test]
fn append_of_concatenation() {
    example(
        "append-of-concatenation",
        r#"
using System.Text;

class Report
{
    string Build(string name, int age)
    {
        var sb = new StringBuilder();
        sb.Append(name + ": " + age); // want "the argument of `Append` is concatenated first"
        sb.Append(name).Append(": ").Append(age);
        return sb.ToString();
    }
}
"#,
    );
}
#[test]
fn regex_built_in_loop() {
    example(
        "regex-built-in-loop",
        r#"
using System.Text.RegularExpressions;

class Scanner
{
    int Count(string[] lines)
    {
        int n = 0;
        foreach (var line in lines)
        {
            var digits = new Regex("[0-9]+"); // want "the same regular expression is built on every round of the loop"
            n += digits.Matches(line).Count;
        }
        return n;
    }
}
"#,
    );
}
#[test]
fn empty_string_comparison() {
    example(
        "empty-string-comparison",
        r#"
class Input
{
    bool Blank(string s) => s == ""; // want "`s == ""` compares whole strings to test for emptiness"

    bool Blank2(string s) => s.Length == 0;
}
"#,
    );
}
#[test]
fn culture_sensitive_comparison() {
    example(
        "culture-sensitive-comparison",
        r#"
using System;

class Paths
{
    bool Hidden(string name) => name.StartsWith(".git"); // want "`StartsWith` compares by the current culture"

    bool Hidden2(string name) => name.StartsWith(".git", StringComparison.Ordinal);
}
"#,
    );
}
#[test]
fn local_clock_read() {
    example(
        "local-clock-read",
        r#"
using System;

class Audit
{
    DateTime Stamp() => DateTime.Now; // want "`DateTime.Now` reads the local time"

    DateTime Utc() => DateTime.UtcNow;
}
"#,
    );
}
#[test]
fn constant_array_argument() {
    example(
        "constant-array-argument",
        r#"
class Csv
{
    string[] Cells(string line) => line.Split(new[] { ',', ';' }); // want "this array of constants is allocated on every call"
}
"#,
    );
}

#[test]
fn query_enumerated_twice() {
    example(
        "query-enumerated-twice",
        r#"
using System.Collections.Generic;
using System.Linq;

class Orders
{
    int Summary(List<int> amounts, List<int> limits)
    {
        var large = amounts.Where(a => a > 100);
        if (large.Any())
        {
            return large.Count(); // want "the query `large` is enumerated again here, and runs again"
        }
        IEnumerable<int> sorted = from a in amounts orderby a select a;
        int total = 0;
        foreach (int limit in limits)
        {
            total += sorted.Count(); // want "the query `sorted` is run again on every pass of the loop"
        }
        var odd = amounts.Where(a => a % 2 == 1);
        bool hit = limits.Any(l => odd.Contains(l));
        return total;
    }

    List<int> Page(List<int> amounts, int skip)
    {
        var query = amounts.Where(a => a > 0);
        int count = query.Count();
        var page = query.Skip(skip).Take(10).ToList();
        var list = amounts.Where(a => a > 1).ToList();
        int first = list.Count + list.Count();
        var once = amounts.Select(a => a * 2);
        foreach (int item in once)
        {
            count += item;
        }
        var again = amounts.Where(a => a > 2);
        again = again.ToList();
        int n = again.Count() + again.Count();
        var buffer = amounts.Skip(1);
        int m = buffer.Count() + buffer.Count();
        return page;
    }
}
"#,
    );
}

/// `TryAdd` and the `char` overloads of `Contains`, `StartsWith` and `EndsWith` are missing
/// on .NET Standard 2.0 and the .NET Framework, so they are suggested only where every
/// target framework has them.
#[test]
fn newer_overloads_follow_the_target_frameworks() {
    let text = r#"
using System.Collections.Generic;

class Seen
{
    void Mark(Dictionary<string, int> counts, string name)
    {
        if (!counts.ContainsKey(name))
        {
            counts.Add(name, 1);
        }
    }

    bool Dotted(string name) => name.Contains(".") || name.StartsWith("/") || name.IndexOf(".") > 0;
}
"#;
    let count = |name: &str, project: Option<&str>| {
        let setup = tx0_rule::testing::Setup { path: "A.cs", project, ..tx0_rule::testing::Setup::default() };
        tx0_rule::testing::run_as(
            &tx0_csharp_rules::pack_with(Vec::new()),
            common::rule(name).as_ref(),
            text,
            &setup,
        )
        .findings
        .len()
    };
    assert_eq!(count("check-then-add", Some("modern")), 1);
    assert_eq!(count("single-character-string-argument", Some("modern")), 3);
    for older in [Some("legacy"), Some(""), None] {
        assert_eq!(count("check-then-add", older), 0, "{older:?}");
        assert_eq!(count("single-character-string-argument", older), 1, "only `IndexOf`, under {older:?}");
    }
}
