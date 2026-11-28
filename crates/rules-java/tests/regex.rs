//! The rules on regular expressions written as string literals.

mod common;

use common::example;

#[test]
fn invalid_regex() {
    example(
        "invalid-regex",
        r#"
import java.util.regex.Pattern;

class Parse {
  void run(String text) {
    String[] a = text.split("("); // want "does not compile: a group is not closed"
    Pattern b = Pattern.compile("[a-z"); // want "does not compile: a `[` is not closed"
    String c = text.replaceAll("{name}", "x"); // want "does not compile: a `{` does not start a repetition"
    boolean d = text.matches("\\i+"); // want "is not an escape"
    Pattern e = Pattern.compile("[z-a]"); // want "a range in a class runs backwards"
    Pattern f = Pattern.compile("(?<year>\\d{4})-\\k<year>");
    String[] g = text.split("\\(");
    Pattern h = Pattern.compile("[]a]");
  }
}
"#,
    );
}

#[test]
fn regex_unmatched_backreference() {
    example(
        "regex-unmatched-backreference",
        r#"
import java.util.regex.Pattern;

class Refs {
  Pattern a = Pattern.compile("(a)\\2"); // want "refers to a group that is not defined before it"
  Pattern b = Pattern.compile("\\1(a)"); // want "refers to a group"
  Pattern c = Pattern.compile("(a)\\1");
}
"#,
    );
}

#[test]
fn regex_duplicate_alternative() {
    example(
        "regex-duplicate-alternative",
        r#"
import java.util.regex.Pattern;

class Files {
  Pattern a = Pattern.compile("\\.(png|jpg|png)$"); // want "repeats an earlier one"
  Pattern b = Pattern.compile("\\.(png|jpg|gif)$");
}
"#,
    );
}

#[test]
fn regex_anchor_binds_one_alternative() {
    example(
        "regex-anchor-binds-one-alternative",
        r#"
import java.util.regex.Pattern;

class Answers {
  Pattern a = Pattern.compile("^yes|no"); // want "`^` applies to one alternative only"
  Pattern b = Pattern.compile("yes|no$"); // want "`$` applies to one alternative only"
  Pattern c = Pattern.compile("^(yes|no)$");
  Pattern d = Pattern.compile("^yes$|^no$");
}
"#,
    );
}

#[test]
fn regex_unmatchable_anchor() {
    example(
        "regex-unmatchable-anchor",
        r#"
import java.util.regex.Pattern;

class Anchors {
  Pattern a = Pattern.compile("a^b"); // want "can never match"
  Pattern b = Pattern.compile("end$x"); // want "can never match"
  Pattern c = Pattern.compile("a^b", Pattern.MULTILINE);
  Pattern d = Pattern.compile("end$\\n?");
  Pattern e = Pattern.compile("(?:^|,)x");
}
"#,
    );
}

#[test]
fn regex_possessive_starves() {
    example(
        "regex-possessive-starves",
        r#"
import java.util.regex.Pattern;

class Possessive {
  Pattern a = Pattern.compile(".*+x"); // want "takes the character that follows it"
  Pattern b = Pattern.compile("[a-z]++c"); // want "takes the character"
  Pattern c = Pattern.compile("[a-z]++1");
  Pattern d = Pattern.compile(".*x");
}
"#,
    );
}

#[test]
fn regex_contradictory_lookahead() {
    example(
        "regex-impossible-lookahead",
        r#"
import java.util.regex.Pattern;

class Lookahead {
  Pattern a = Pattern.compile("(?=a)b"); // want "contradicts the character after it"
  Pattern b = Pattern.compile("(?!a)a"); // want "contradicts"
  Pattern c = Pattern.compile("(?=a)a");
  Pattern d = Pattern.compile("(?=a)b", Pattern.CASE_INSENSITIVE);
}
"#,
    );
}

#[test]
fn regex_nested_quantifier() {
    example(
        "regex-nested-quantifier",
        r#"
import java.util.regex.Pattern;

class Slow {
  Pattern a = Pattern.compile("(a+)+$"); // want "exponential time"
  Pattern b = Pattern.compile("^(\\w+\\s?)*$"); // want "exponential time"
  Pattern c = Pattern.compile("(\\w+,)*");
  Pattern d = Pattern.compile("(?>a+)+");
  Pattern e = Pattern.compile("(a++)+");
}
"#,
    );
}

#[test]
fn regex_empty_repeat() {
    example(
        "regex-empty-repeat",
        r#"
import java.util.regex.Pattern;

class Empty {
  Pattern a = Pattern.compile("(a*)*"); // want "repeats a part that can match nothing"
  Pattern b = Pattern.compile("(?:x?)+y"); // want "can match nothing"
  Pattern c = Pattern.compile("(ab?)*");
}
"#,
    );
}

#[test]
fn regex_duplicate_class_member() {
    example(
        "regex-duplicate-class-member",
        r#"
import java.util.regex.Pattern;

class Classes {
  Pattern a = Pattern.compile("[\\w_]+"); // want "lists `_` more than once"
  Pattern b = Pattern.compile("[a-zA-Z.-_]"); // want "more than once"
  Pattern c = Pattern.compile("[a-zA-Z0-9_.-]");
  Pattern d = Pattern.compile("[aA]", Pattern.CASE_INSENSITIVE);
}
"#,
    );
}

#[test]
fn regex_single_member_class() {
    example(
        "regex-single-member-class",
        r#"
import java.util.regex.Pattern;

class Single {
  Pattern a = Pattern.compile("[a]bc"); // want "`[a]` matches the same as `a`"
  Pattern b = Pattern.compile("a[.]b");
  Pattern c = Pattern.compile("[ab]");
}
"#,
    );
}

#[test]
fn regex_empty_group() {
    example(
        "regex-empty-group",
        r#"
import java.util.regex.Pattern;

class Groups {
  Pattern a = Pattern.compile("foo()bar"); // want "has an empty group"
  Pattern b = Pattern.compile("x(?:)y"); // want "has an empty group"
  Pattern c = Pattern.compile("x(y)z");
}
"#,
    );
}

#[test]
fn regex_repeated_spaces() {
    example(
        "regex-repeated-spaces",
        r#"
class Spaces {
  String[] split(String line) {
    String[] a = line.split("a   b"); // want "several spaces in a row"
    String[] b = line.split("a {3}b");
    return a.length > 0 ? a : b;
  }
}
"#,
    );
}

#[test]
fn regex_redundant_quantifier() {
    example(
        "regex-redundant-quantifier",
        r#"
import java.util.regex.Pattern;

class Quantifiers {
  Pattern a = Pattern.compile("ab{1}c"); // want "`{1}` changes nothing"
  Pattern b = Pattern.compile("ab{0}c"); // want "`{0}` removes the part before it"
  Pattern c = Pattern.compile("ab{2}c");
}
"#,
    );
}

#[test]
fn regex_char_alternation() {
    example(
        "regex-char-alternation",
        r#"
import java.util.regex.Pattern;

class Choice {
  Pattern a = Pattern.compile("(a|b|c)+"); // want "a choice between single characters"
  Pattern b = Pattern.compile("(ab|c)+");
}
"#,
    );
}

#[test]
fn regex_redundant_group() {
    example(
        "regex-redundant-group",
        r#"
import java.util.regex.Pattern;

class Group {
  Pattern a = Pattern.compile("(?:abc)d"); // want "changes nothing"
  Pattern b = Pattern.compile("(?:abc)+d");
  Pattern c = Pattern.compile("(?:a|b)d");
}
"#,
    );
}

#[test]
fn regex_lazy_at_end() {
    example(
        "regex-lazy-at-end",
        r#"
class Comments {
  String strip(String html) {
    String a = html.replaceAll("<!--.*?", ""); // want "matches nothing in a search"
    String b = html.replaceAll("<!--.*?-->", "");
    return a + b;
  }
}
"#,
    );
}

#[test]
fn regex_unicode_case_missing() {
    example(
        "regex-unicode-case-missing",
        r#"
import java.util.regex.Pattern;

class Case {
  Pattern a = Pattern.compile("straße", Pattern.CASE_INSENSITIVE); // want "only for ASCII letters"
  Pattern b = Pattern.compile("(?i)café"); // want "only for ASCII letters"
  Pattern c = Pattern.compile("straße", Pattern.CASE_INSENSITIVE | Pattern.UNICODE_CASE);
  Pattern d = Pattern.compile("street", Pattern.CASE_INSENSITIVE);
}
"#,
    );
}
