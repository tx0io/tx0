//! The rules that read the patterns given to the `preg_*` functions.

mod common;

use common::example;

#[test]
fn regex_empty_repeat() {
    example(
        "regex-empty-repeat",
        r#"<?php
$a = preg_match('/(a*)*b/', $s); // want "repeats a part that can match nothing"
$b = preg_match('/^(\d?)+$/', $s); // want "repeats a part that can match nothing"
$c = preg_match('/(a+)*b/', $s);
$d = preg_match('/(a*){2}/', $s);
$e = preg_match('/(?:)*/', $s);
$f = preg_match('/(a*)*b/x', $s);
"#,
    );
}

#[test]
fn regex_duplicate_alternative() {
    example(
        "regex-duplicate-alternative",
        r#"<?php
$a = preg_match('/\.(png|jpg|png)$/', $name); // want "repeats an earlier one"
$b = preg_match('/^(get|post|put)$/i', $method);
$c = preg_match('/(a|ab)(c|bcd)/', $s);
$d = preg_match($pattern, $s);
"#,
    );
}

#[test]
fn regex_unmatchable_anchor() {
    example(
        "regex-unmatchable-anchor",
        r#"<?php
$a = preg_match('/a^b/', $s); // want "can never match"
$b = preg_match('/end$x/', $s); // want "can never match"
$c = preg_match('/a\zb/', $s); // want "can never match"
$d = preg_match('/a^b/m', $s);
$e = preg_match('/^a|b$/', $s);
$f = preg_match('/x$\n/', $s);
$g = preg_match('/(^|,)a/', $s);
$h = preg_match('/(?m)a$b/', $s);
"#,
    );
}

#[test]
fn regex_anchor_binds_one_alternative() {
    example(
        "regex-anchor-binds-one-alternative",
        r#"<?php
$a = preg_match('/^yes|no|maybe$/', $answer); // want "`^` applies to one alternative only"
$b = preg_match('/yes|no$/', $answer); // want "`$` applies to one alternative only"
$c = preg_match('/^(yes|no)$/', $answer);
$d = preg_match('/^yes$|^no$/', $answer);
$e = preg_match('/yes|no/', $answer);
$f = preg_match('/^\s+|\s+$/', $s);
$g = preg_match('/^-|-$|[^-a-z0-9]/', $slug);
$j = preg_replace('/^0x|[:\-. ]/i', '', $value);
$h = preg_match('/^skel$|_skel$/', $dir);
$i = preg_match('/^\.|index\.php/', $file); // want "`^` applies to one alternative only"
"#,
    );
}

#[test]
fn regex_unmatched_backreference() {
    example(
        "regex-unmatched-backreference",
        r#"<?php
$a = preg_match('/(a)\2/', $s); // want "`\2` refers to a group"
$b = preg_match('/\1(a)/', $s); // want "`\1` refers to a group"
$c = preg_match('/(["\'])(.*)\1/', $s);
$d = preg_match('/(?:\1b|(a))+/', $s);
$e = preg_match('/(?:\2b|(a))+/', $s); // want "`\2` refers to a group"
"#,
    );
}

#[test]
fn regex_impossible_lookahead() {
    example(
        "regex-impossible-lookahead",
        r#"<?php
$a = preg_match('/(?=a)b/', $s); // want "contradicts the character after it"
$b = preg_match('/(?!a)a/', $s); // want "contradicts the character after it"
$c = preg_match('/(?=a)a/', $s);
$d = preg_match('/(?!a)b/', $s);
$e = preg_match('/(?=A)a/i', $s);
"#,
    );
}

#[test]
fn regex_possessive_starves() {
    example(
        "regex-possessive-starves",
        r#"<?php
$a = preg_match('/".*+"/', $s); // want "takes the character that follows it"
$b = preg_match('/\d++5/', $s); // want "takes the character that follows it"
$c = preg_match('/"[^"]*+"/', $s);
$d = preg_match('/\d++x/', $s);
$e = preg_match('/a*+A/i', $s);
"#,
    );
}

#[test]
fn grapheme_in_regex_class() {
    example(
        "grapheme-in-regex-class",
        "<?php\n$a = preg_replace('/[e\u{301}]/u', 'e', $s); // want \"splits a character\"\n$b = preg_replace('/[\u{e9}]/u', 'e', $s);\n$c = preg_replace('/e\u{301}/u', 'e', $s);\n$d = preg_replace('/[\\x{1F600}-\\x{1F64F}\\x{200D}\\x{FE0F}]/u', '', $s);\n$e = preg_replace('/[\u{200d}]/u', '', $s);\n",
    );
}

#[test]
fn regex_empty_alternative() {
    example(
        "regex-empty-alternative",
        r#"<?php
$a = preg_match('/jpg|png|/', $name); // want "match any subject"
$b = preg_match('/^(a||b)$/', $s); // want "makes this choice optional"
$c = preg_match('/^(a|b|)$/', $s);
$d = preg_match('/^items?(s|)$/', $s);
$e = preg_match('/jpg|png/', $name);
"#,
    );
}

#[test]
fn regex_multibyte_without_utf() {
    example(
        "regex-multibyte-without-utf",
        r#"<?php
$a = preg_replace('/[äöü]/', '', $s); // want "`ä` is several bytes"
$b = preg_match('/^é+$/', $s); // want "`é` is several bytes"
$c = preg_replace('/[äöü]/u', '', $s);
$d = preg_replace('/äöü/', '', $s);
$e = preg_match('/^[a-z]+$/', $s);
$f = preg_replace('/[\x{e9}\xe8]/', 'e', $s);
"#,
    );
}

#[test]
fn regex_replacement_missing_group() {
    example(
        "regex-replacement-missing-group",
        r#"<?php
$a = preg_replace('/(\d+)-(\d+)/', '$2.$3', $s); // want "refers to group 3, but the pattern has 2 groups"
$b = preg_replace('/\s+/', '\1', $s); // want "refers to group 1, but the pattern has no groups"
$c = preg_replace('/(\d+)-(\d+)/', '${2}.$1', $s);
$d = preg_replace('/\s+/', '$0', $s);
$e = preg_replace('/(a)/', 'costs $ 5', $s);
$f = preg_replace('/(a)/', $replacement, $s);
$g = preg_replace('/(a)/', '\\$2 costs', $s);
$h = preg_replace('/(a)/', "\\\\2", $s);
"#,
    );
}

#[test]
fn regex_lazy_at_end() {
    example(
        "regex-lazy-at-end",
        r#"<?php
$a = preg_match('/id=(.*?)/', $url, $m); // want "matches nothing"
$b = preg_replace('/<!--.*?/', '', $html); // want "matches nothing"
$c = preg_match('/id=(.*?)&/', $url, $m);
$d = preg_match('/id=(.*?)$/', $url, $m);
$e = preg_match('/id=(.+?)/', $url, $m);
$f = preg_match('/id=(.*?)/U', $url, $m);
"#,
    );
}

#[test]
fn regex_duplicate_class_member() {
    example(
        "regex-duplicate-class-member",
        r#"<?php
$a = preg_match('/^[a-zA-Z_0-9.-_]+$/', $name); // want "lists"
$b = preg_match('/^[\w_]+$/', $name); // want "lists `_` more than once"
$c = preg_match('/^[a-z0-9._-]+$/', $name);
$d = preg_match('/^[a-zA-Z]+$/i', $name);
"#,
    );
}

#[test]
fn regex_empty_group() {
    example(
        "regex-empty-group",
        r#"<?php
$a = preg_match('/foo()bar/', $s); // want "empty group"
$b = preg_match('/foo(?:)bar/', $s); // want "empty group"
$c = preg_match('/foo(?=)bar/', $s);
$d = preg_match('/foo(x)bar/', $s);
"#,
    );
}

#[test]
fn regex_single_member_class() {
    example(
        "regex-single-member-class",
        r#"<?php
$a = preg_match('/[a]b/', $s); // want "`[a]` matches the same as `a`"
$b = preg_match('/a[.]b/', $s);
$c = preg_match('/[^a]b/', $s);
$d = preg_match('/[ab]/', $s);
"#,
    );
}

#[test]
fn regex_char_alternation() {
    example(
        "regex-char-alternation",
        r#"<?php
$a = preg_match('/(a|b|c)/', $s); // want "a choice between single characters"
$b = preg_match('/(ab|c)/', $s);
$c = preg_match('/[abc]/', $s);
"#,
    );
}

#[test]
fn regex_redundant_group() {
    example(
        "regex-redundant-group",
        r#"<?php
$a = preg_match('/(?:abc)d/', $s); // want "changes nothing"
$b = preg_match('/(?:abc)+d/', $s);
$c = preg_match('/(?:a|b)d/', $s);
$d = preg_match('/(abc)d/', $s);
"#,
    );
}

#[test]
fn regex_redundant_quantifier() {
    example(
        "regex-redundant-quantifier",
        r#"<?php
$a = preg_match('/a{1}b/', $s); // want "`{1}` changes nothing"
$b = preg_match('/a{0}b/', $s); // want "`{0}` removes the part"
$c = preg_match('/a{2}b/', $s);
$d = preg_match('/a{1,2}b/', $s);
"#,
    );
}

#[test]
fn regex_repeated_spaces() {
    example(
        "regex-repeated-spaces",
        r#"<?php
$a = preg_match('/a   b/', $s); // want "several spaces in a row"
$b = preg_match('/a {3}b/', $s);
$c = preg_match('/a b/', $s);
"#,
    );
}

#[test]
fn regex_long_form_shorthand() {
    example(
        "regex-long-form-shorthand",
        r#"<?php
$a = preg_match('/^[0-9]+$/', $s); // want "`[0-9]` is `\d`"
$b = preg_match('/^a{0,1}$/', $s); // want "`{0,1}` is `?`"
$c = preg_match('/^a{1,}$/', $s); // want "`{1,}` is `+`"
$d = preg_match('/^[0-9]+$/u', $s);
$e = preg_match('/^\d+$/', $s);
$f = preg_match('/^a\{0,1}$/', $s);
"#,
    );
}

#[test]
fn reluctant_any_before_delimiter() {
    example(
        "reluctant-any-before-delimiter",
        r#"<?php
$a = preg_match('/"(.*?)"/', $s, $m); // want "negated class of the delimiter"
$b = preg_match('/"([^"]*)"/', $s, $m);
$c = preg_match('/"(.*?)end/', $s, $m);
$d = preg_match('/"(.*?)"/U', $s, $m);
$e = preg_match('/"(.*?)"\s*:/', $s, $m);
"#,
    );
}

#[test]
fn complex_regex() {
    let long = "(a|b|c)(d|e|f)(g|h|i)(j|k|l)(m|n|o)(p|q|r)";
    example(
        "complex-regex",
        &format!(
            "<?php\n$a = preg_match('/^{long}$/', $s); // want \"scores more than 20\"\n$b = preg_match('/^(a|b)c+$/', $s);\n"
        ),
    );
}
