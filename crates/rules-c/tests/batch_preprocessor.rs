//! Rules about the preprocessor: directives, guards and macro definitions.

mod common;

use common::example_plain;

#[test]
fn include_guard_defines_other_name() {
    let text = "#ifndef PARSER_H\n#define PARSRE_H\n\nstruct parser { int depth; };\n\n#endif\n";
    let found = common::findings_at("include-guard-defines-other-name", "parser.h", text);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("the guard tests `PARSER_H` but defines `PARSRE_H`"));
    let fixed = text.replace("PARSRE_H", "PARSER_H");
    assert!(common::findings_at("include-guard-defines-other-name", "parser.h", &fixed).is_empty());
    assert!(common::findings_at("include-guard-defines-other-name", "parser.c", text).is_empty());
    // Code before or after the guard, or a comment above it, makes it no guard of the whole file.
    let skipped = ["a declaration before", "a function after", "comment lines"];
    let setup = tx0_rule::testing::Setup { path: "parser.h", ..tx0_rule::testing::Setup::default() };
    common::example_as(
        "include-guard-defines-other-name",
        &setup,
        &skipped,
        "#ifndef PARSER_H\n#define PARSRE_H // want \"the guard tests `PARSER_H` but defines `PARSRE_H`\"\n\nstruct parser { int depth; };\n\n#endif\n",
    );
    common::example_as(
        "include-guard-defines-other-name",
        &setup,
        &skipped,
        "#ifndef LEXER_H\n#define LEXER_H\n\nstruct lexer { int line; };\n\n#endif\n",
    );
}
#[test]
fn undef_directive() {
    example_plain(
        "undef-directive",
        r#"
#define LIMIT 10
int table[LIMIT];
#undef LIMIT // want "`#undef LIMIT` makes the meaning of `LIMIT` depend on the place"
"#,
    );
}
#[test]
fn macro_defined_in_function() {
    example_plain(
        "macro-defined-in-function",
        r#"
int scaled(int x)
{
#define FACTOR 4 // want "`FACTOR` is defined in a function but stays defined to the end of the file"
  return x * FACTOR;
}
"#,
    );
}
#[test]
fn stringize_with_paste() {
    example_plain(
        "stringize-with-paste",
        r#"
#define NAMED(n) #n ## _suffix // want "the body of `NAMED` applies `#` and `##`, in an unspecified order"
#define QUOTE(n) #n
#define JOIN(a, b) a ## b
"#,
    );
}
#[test]
fn directive_in_macro_arguments() {
    example_plain(
        "directive-in-macro-arguments",
        r#"
#define PAIR(a, b) ((a) + (b))
int pick(int x, int y)
{
  return PAIR(x,
#ifdef WIDE // want "this directive is inside the arguments of the macro `PAIR`"
    y * 2
#else // want "inside the arguments of the macro `PAIR`"
    y
#endif // want "inside the arguments of the macro `PAIR`"
  );
}
"#,
    );
}
#[test]
fn include_after_code() {
    example_plain(
        "include-after-code",
        r#"
#include <stdio.h>

int first(void)
{
  return 1;
}

#include <stdlib.h> // want "this `#include` comes after code that cannot see what it declares"
"#,
    );
}
#[test]
fn header_name_undefined_character() {
    example_plain(
        "header-name-undefined-character",
        r#"
#include <stdio.h>
#include "sys\config.h" // want "holds a backslash, which is undefined"
#include "sys/limits.h"
"#,
    );
}
#[test]
fn include_absolute_path() {
    example_plain(
        "include-absolute-path",
        r#"
#include <stdio.h>
#include "/opt/vendor/include/config.h" // want "this header is named by an absolute path"
"#,
    );
}
#[test]
fn macro_named_like_keyword() {
    example_plain(
        "macro-named-like-keyword",
        r#"
#define private static // want "the macro `private` changes the meaning of a keyword"
#ifndef HAVE_INLINE
#define inline
#endif
"#,
    );
}
#[test]
fn lowercase_object_macro() {
    example_plain(
        "lowercase-object-macro",
        r#"
#define buffer_size 512 // want "the macro `buffer_size` is named like a variable"
#define BUFFER_SIZE 512
#define bool _Bool
"#,
    );
}
#[test]
fn defined_in_macro_body() {
    example_plain(
        "defined-in-macro-body",
        r#"
#define HAVE_TLS defined(USE_OPENSSL) // want "`HAVE_TLS` expands to `defined`, which is undefined in a condition"
#if defined(USE_OPENSSL)
#define HAVE_SSL 1
#endif
"#,
    );
}
#[test]
fn directive_extra_tokens() {
    example_plain(
        "directive-extra-tokens",
        r#"
#ifdef DEBUG
int verbose = 1;
#endif DEBUG // want "`#endif` takes no `DEBUG` here"
#ifndef NDEBUG
int checks = 1;
#endif /* NDEBUG */
"#,
    );
}
#[test]
fn macro_redefined() {
    example_plain(
        "macro-redefined",
        r#"
#define TIMEOUT 30
#define RETRIES 3
#ifdef SLOW
#define DELAY 10
#else
#define DELAY 1
#endif
#define RETRIES 3
#define TIMEOUT 60 // want "`TIMEOUT` is defined again with another body"
#undef DELAY
#define DELAY 5
"#,
    );
}
#[test]
fn endif_comment_mismatch() {
    example_plain(
        "endif-comment-mismatch",
        r#"
#ifdef USE_POLL
int poller;
#else /* !USE_POLL */
int selector;
#endif /* USE_EPOLL */ // want "this comment names `USE_EPOLL`, which the opening condition does not test"
#if defined(HAVE_TLS) && HAVE_TLS_V2
int tls;
#endif /* HAVE_TLS */
"#,
    );
}
#[test]
fn macro_parameter_unused() {
    example_plain(
        "macro-parameter-unused",
        r#"
#define SCALE(x, factor) ((x) * 2) // want "the parameter `factor` of `SCALE` is not used in its body"
#define IGNORE(x)
#define TRACE(fmt, x) do { } while (0)
#define ADD(a, b) ((a) + (b))
"#,
    );
}
