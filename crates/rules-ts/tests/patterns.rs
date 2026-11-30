mod common;

use common::example;

#[test]
fn property_escape_without_unicode_flag() {
    example(
        "property-escape-without-unicode-flag",
        r#"
export const word = /\p{L}+/; // want "without the `u` flag"
export const fine = /\p{L}+/u;
"#,
    );
}

#[test]
fn multi_code_point_in_class() {
    example(
        "multi-code-point-in-class",
        r#"
export const smile = /[😀]/; // want "without the `u` flag, this class splits a character"
export const fine = /[😀]/u;
export const thumbs = /[👍🏻]/u; // want "this class splits a character made of several code points"
export const marks = /[̀-ͯ]/g; // want "this class lists combining marks as raw characters, which are invisible in the source"
export const notMarks = /[^̀-ͯ]/; // want "combining marks as raw characters"
export const tone = /[🏻-🏿]/; // want "without the `u` flag, this class splits a character"
export const escaped = /[\u0300-\u036f]/g;
"#,
    );
}

#[test]
fn multi_code_point_in_class_with_a_mark_after_a_letter() {
    example(
        "multi-code-point-in-class",
        "export const accent = /[e\u{301}]/; // want \"this class splits a character made of several code points\"\nexport const outside = /e\u{301}/;\n",
    );
}

mod fixes;

#[test]
fn multi_code_point_in_class_fixes() {
    let text = "export const strip = (s: string) => s.normalize(\"NFD\").replace(/[\u{300}-\u{36f}]/g, \"\");\nexport const tones = /[\u{1f3fb}-\u{1f3ff}]/u;\n";
    let (out, applicabilities) = fixes::fixed("multi-code-point-in-class", text);
    assert_eq!(applicabilities, [tx0_diagnostics::Applicability::Safe; 2]);
    assert_eq!(
        out,
        "export const strip = (s: string) => s.normalize(\"NFD\").replace(/[\\u0300-\\u036f]/g, \"\");\nexport const tones = /[\\ud83c\\udffb-\\ud83c\\udfff]/u;\n"
    );
}

#[test]
fn lazy_quantifier_at_end() {
    example(
        "lazy-quantifier-at-end",
        r#"
export const tag = /<.+?/; // want "this pattern ends with a lazy quantifier"
export const fine = /<.+?>/;
"#,
    );
}

#[test]
fn alternatives_of_one_char() {
    example(
        "alternatives-of-one-char",
        r#"
export const sign = /(\+|-|=)\d/; // want "this alternation of single characters is a character class"
export const fine = /[+=-]\d/;
"#,
    );
}

#[test]
fn regexp_constructor_with_literal() {
    example(
        "regexp-constructor-with-literal",
        r#"
export const digits = new RegExp("\\d+", "g"); // want "this pattern is a literal"
export function dynamic(p: string) {
  return new RegExp(p);
}
"#,
    );
}

#[test]
fn replacement_group_missing() {
    example(
        "replacement-group-missing",
        r#"
export const swap = "a-b".replace(/(\w)-(\w)/, "$2-$3"); // want "`$3` refers to a group that the pattern does not have"
export const fine = "a-b".replace(/(\w)-(\w)/, "$2-$1");
"#,
    );
}

#[test]
fn stateful_global_regex_test() {
    example(
        "stateful-global-regex-test",
        r#"
const WORD = /\w+/g;
export function hasWord(s: string) {
  return WORD.test(s); // want "this regular expression keeps `lastIndex` between calls"
}
"#,
    );
}

#[test]
fn verbose_regex_quantifier() {
    example(
        "verbose-regex-quantifier",
        r#"
export const n = /[0-9]{1,}/; // want "`{1,}` is written `+`"
export const m = /\d+/;
"#,
    );
}

#[test]
fn one_member_char_set() {
    example(
        "one-member-char-set",
        r#"
export const dot = /a[.]b/; // want "this pattern has a class with a single character"
export const range = /a[.,]b/;
"#,
    );
}

#[test]
fn empty_repetition() {
    example(
        "empty-repetition",
        r#"
export const spaces = /(\s*)*$/; // want "this pattern repeats a group that can match nothing"
export const fine = /(\s+)*$/;
"#,
    );
}

#[test]
fn regex_complexity() {
    example(
        "regex-complexity",
        r#"
export const email = /^(([^<>()[\]\\.,;:\s@"]+(\.[^<>()[\]\\.,;:\s@"]+)*)|(".+"))@((\[[0-9]{1,3}\.[0-9]{1,3}\.[0-9]{1,3}\.[0-9]{1,3}])|(([a-zA-Z\-0-9]+\.)+[a-zA-Z]{2,}))$/; // want "this pattern has a complexity of"
export const word = /\w+/;
"#,
    );
}

#[test]
fn replace_with_global_regex() {
    example(
        "replace-with-global-regex",
        r#"
export const dashed = (s: string) => s.replace(/ /g, "-"); // want "this replaces a fixed string everywhere"
export const first = (s: string) => s.replace(/ /, "-");
"#,
    );
}

#[test]
fn match_used_as_boolean() {
    example(
        "match-used-as-boolean",
        r#"
export function isNumber(s: string) {
  if (s.match(/^\d+$/)) { // want "`match` builds an array only to be tested"
    return true;
  }
  return /^\d+$/.test(s);
}
"#,
    );
}
