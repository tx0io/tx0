mod common;

use common::example;

#[test]
fn regex_exponential_backtracking() {
    example(
        "regex-exponential-backtracking",
        r#"
using System;
using System.Text.RegularExpressions;

public class Names
{
    static readonly Regex Name = new Regex(@"^(\w+\s?)*$"); // want "exponential time"
    static readonly Regex Bounded = new Regex(@"^(\w+\s?)*$", RegexOptions.None, TimeSpan.FromSeconds(1));
    static readonly Regex Fast = new Regex(@"^(\S+\s+)*x$");

    public bool Check(string s) => Regex.IsMatch(s, "(a|a)*b"); // want "exponential time"
}
"#,
    );
}

#[test]
fn regex_backtracking_on_input() {
    example(
        "regex-backtracking-on-input",
        r#"
using System.Text.RegularExpressions;

public class Controller
{
    public bool Find([FromQuery] string q) => Regex.IsMatch(q, @"^(\w+\s?)*$"); // want "request input from"

    public bool Local(string s) => Regex.IsMatch(s, @"^(\w+\s?)*$");
}
"#,
    );
}
