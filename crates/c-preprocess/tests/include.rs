//! Includes, conditionals and the cache of headers.

mod support;

use support::{config, normalize, preprocess_with};
use tx0_c_preprocess::{Session, Severity};

#[test]
fn quote_and_angle_search() {
    let mut session = Session::new();
    session.add_file("/p/src/main.c", "#include \"a.h\"\n#include <b.h>\n#include \"b.h\"\n");
    session.add_file("/p/src/a.h", "a_local\n");
    session.add_file("/p/inc/a.h", "a_inc\n");
    session.add_file("/p/inc/b.h", "b_inc\n");
    session.add_file("/p/quote/b.h", "b_quote\n");
    let mut config = config("gnu17");
    config.include_dirs.push("/p/inc".into());
    config.quote_dirs.push("/p/quote".into());
    config.no_std_inc = true;
    let unit = session.preprocess(&config, "/p/src/main.c".as_ref());
    assert_eq!(unit.text(&session), "a_local b_inc b_quote");
}

#[test]
fn include_next_continues_after_the_directory_of_the_current_file() {
    let mut session = Session::new();
    session.add_file("/p/main.c", "#include <x.h>\n");
    session.add_file("/p/one/x.h", "one\n#include_next <x.h>\n");
    session.add_file("/p/two/x.h", "two\n#include_next <x.h>\n");
    session.add_file("/p/three/x.h", "three\n");
    let mut config = config("gnu17");
    config.no_std_inc = true;
    config.include_dirs.extend(["/p/one".into(), "/p/two".into(), "/p/three".into()]);
    let unit = session.preprocess(&config, "/p/main.c".as_ref());
    assert_eq!(unit.text(&session), "one two three");
}

#[test]
fn has_include_and_computed_includes() {
    let source = "#if __has_include(\"h.h\") && !__has_include(<nope.h>)\nyes\n#endif\n#define H \"h.h\"\n#include H\n#define S(x) #x\n#include S(h.h)\n";
    let (session, unit) = preprocess_with("gnu17", source, &[("h.h", "h\n")]);
    assert_eq!(unit.text(&session), "yes h h");
}

#[test]
fn guarded_and_once_files_are_read_once() {
    let source = "#include \"g.h\"\n#include \"g.h\"\n#include \"o.h\"\n#include \"o.h\"\n#import \"i.h\"\n#import \"i.h\"\n";
    let headers =
        [("g.h", "#ifndef G\n#define G\ng\n#endif\n"), ("o.h", "#pragma once\no\n"), ("i.h", "i\n")];
    let (session, unit) = preprocess_with("gnu17", source, &headers);
    assert_eq!(unit.text(&session), "g o i");
    assert_eq!(unit.stats.guard_skips, 1);
    assert_eq!(unit.stats.once_skips, 2);
}

#[test]
fn a_guard_with_a_token_after_it_does_not_count() {
    let source = "#include \"g.h\"\n#include \"g.h\"\n";
    let (session, unit) =
        preprocess_with("gnu17", source, &[("g.h", "#ifndef G\n#define G\ng\n#endif\nafter\n")]);
    assert_eq!(unit.text(&session), "g after after");
    assert_eq!(unit.stats.guard_skips, 0);
}

#[test]
fn conditionals() {
    let source = r"#if 0
#if garbage ' here
#endif
skipped
#elif 1 + 1 == 2
two
#else
not
#endif
#ifdef __STDC__
stdc
#endif
#if -1 > 0u && (0 || 1 ? 2 : 1 / 0) == 2 && 'ab' == 24930 && 0x7fffffffffffffff + 0 > 0
arith
#endif
#define D
#elifdef D
#endif
#if 0
#elifdef D
elifdef
#endif
";
    assert_eq!(support::expand_std("c23", source), normalize("two stdc arith elifdef"));
}

#[test]
fn errors_are_reported_with_their_severity() {
    let (_, unit) = preprocess_with("gnu17", "#include \"missing.h\"\n#error stop\n#warning careful\n", &[]);
    let severities: Vec<Severity> = unit.diagnostics.iter().map(|d| d.severity).collect();
    assert_eq!(severities, [Severity::Fatal, Severity::Error, Severity::Warning]);
}

#[test]
fn embed_gives_integers() {
    let source = "int a[] = {\n#embed \"d.bin\"\n};\nint b[] = {\n#embed \"d.bin\" limit(2) prefix(0,) suffix(,9)\n};\n#if __has_embed(\"d.bin\") == __STDC_EMBED_FOUND__ && __has_embed(\"d.bin\" limit(0)) == 2\nok\n#endif\n";
    let (session, unit) = preprocess_with("c23", source, &[("d.bin", "abc")]);
    assert_eq!(unit.text(&session), normalize("int a[] = { 97,98,99 }; int b[] = { 0, 97,98 ,9 }; ok"));
}

const HEADERS: &[(&str, &str)] = &[
    (
        "common.h",
        "#ifndef COMMON_H\n#define COMMON_H\n#include \"leaf.h\"\ntypedef int common_t;\n#define TWICE(x) ((x) + (x))\n#endif\n",
    ),
    (
        "leaf.h",
        "#pragma once\n#ifdef WIDE\ntypedef long leaf_t;\n#else\ntypedef short leaf_t;\n#endif\nint leaf_value = LEAF_INIT;\n",
    ),
];

/// Preprocesses two units that include the same headers in one session, with and without
/// the cache, and returns both outputs.
fn two_units(first: &str, second: &str) -> (Vec<String>, Vec<String>, Session) {
    let mut outputs = Vec::new();
    let mut cached = Session::new();
    let mut plain = Session::new();
    plain.set_caching(false);
    for session in [&mut cached, &mut plain] {
        for (name, text) in HEADERS {
            session.add_file(format!("/c/{name}"), text);
        }
        session.add_file("/c/one.c", first);
        session.add_file("/c/two.c", second);
        let mut out = Vec::new();
        for main in ["/c/one.c", "/c/two.c"] {
            let unit = session.preprocess(&config("gnu17"), main.as_ref());
            out.push(unit.text(session));
        }
        outputs.push(out);
    }
    let plain_out = outputs.pop().expect("plain");
    let cached_out = outputs.pop().expect("cached");
    (cached_out, plain_out, cached)
}

#[test]
fn the_cache_reuses_headers_across_units() {
    let source = "#define LEAF_INIT 3\n#include \"common.h\"\ncommon_t x = TWICE(leaf_value);\n";
    let (cached, plain, session) = two_units(source, source);
    assert_eq!(cached, plain);
    assert!(session.cached_headers() >= 2);
    // The second unit replays the cached header instead of reading it.
    let mut session = session;
    let unit = session.preprocess(&config("gnu17"), "/c/two.c".as_ref());
    assert_eq!(unit.stats.headers_read, 0);
    assert_eq!(unit.stats.cache_hits, 1);
    assert!(unit.stats.tokens_from_cache > 0);
}

#[test]
fn a_header_is_read_again_when_a_macro_it_tested_differs() {
    let first = "#define LEAF_INIT 3\n#include \"common.h\"\n";
    let second = "#define LEAF_INIT 4\n#define WIDE\n#include \"common.h\"\nTWICE(1)\n";
    let (cached, plain, mut session) = two_units(first, second);
    assert_eq!(cached, plain);
    assert!(cached[1].contains("long") && cached[1].contains('4'), "{}", cached[1]);
    let unit = session.preprocess(&config("gnu17"), "/c/two.c".as_ref());
    assert_eq!(unit.stats.cache_hits, 1, "the variant of the second unit is cached as well");
}

#[test]
fn headers_using_the_counter_are_reused_only_at_the_same_count() {
    let mut session = Session::new();
    session.add_file("/c/c.h", "int v = __COUNTER__;\n");
    session.add_file("/c/one.c", "__COUNTER__\n#include \"c.h\"\n__COUNTER__\n");
    session.add_file("/c/two.c", "#include \"c.h\"\n__COUNTER__\n");
    let first = session.preprocess(&config("gnu17"), "/c/one.c".as_ref());
    let again = session.preprocess(&config("gnu17"), "/c/one.c".as_ref());
    let other = session.preprocess(&config("gnu17"), "/c/two.c".as_ref());
    assert_eq!(first.text(&session), "0 int v = 1 ; 2");
    assert_eq!(again.text(&session), first.text(&session));
    assert_eq!(again.stats.cache_hits, 1);
    assert_eq!(other.text(&session), "int v = 0 ; 1");
    assert_eq!(other.stats.cache_hits, 0);
}

#[test]
fn the_expansion_map_leads_back_to_the_source() {
    let source = "#define INNER(x) [x]\n#define OUTER(y) INNER(y + 1)\nOUTER(v)\n";
    let (session, unit) = preprocess_with("gnu17", source, &[]);
    assert_eq!(unit.text(&session), "[ v + 1 ]");
    let text = session.file_text(unit.main.expect("main"));
    let spelled = |i: usize| {
        let s = unit.spelling(&session, i);
        String::from_utf8_lossy(&text[s.range.start as usize..s.range.end as usize]).into_owned()
    };
    // `[` is spelled in INNER's body, `v` in the use of OUTER, `+` in OUTER's body.
    assert_eq!(spelled(0), "[");
    let line_of =
        |i: usize| session.line_column(unit.main.unwrap(), unit.spelling(&session, i).range.start).0;
    assert_eq!((line_of(0), line_of(1), line_of(2)), (1, 3, 2));
    let names = |i: usize| -> Vec<String> {
        unit.map
            .chain(unit.tokens[i].loc)
            .iter()
            .map(|s| {
                format!(
                    "{}{}",
                    String::from_utf8_lossy(session.spelling(s.macro_name)),
                    if s.argument { "(arg)" } else { "" }
                )
            })
            .collect()
    };
    assert_eq!(names(0), ["INNER", "OUTER"]);
    assert_eq!(names(1), ["INNER(arg)", "OUTER(arg)"]);
    assert_eq!(names(2), ["INNER(arg)", "OUTER"]);
    // Every token expands at the use of OUTER on line 3.
    for i in 0..unit.tokens.len() {
        let point = unit.map.expansion_point(unit.tokens[i].loc);
        let (_, offset) = session.locate(point).expect("a file location");
        assert_eq!(session.line_column(unit.main.unwrap(), offset).0, 3);
    }
}

#[test]
fn the_rendering_parses_and_maps_back() {
    let source = "#define DECL(t, n) t n = 0;\nDECL(int, a)\nint f(void) { return a; }\n";
    let (session, unit) = preprocess_with("gnu17", source, &[]);
    let (rendered, tree) = unit.parse(&session);
    assert!(tree.errors().is_empty());
    let at = rendered.text.windows(1).position(|w| w == b"a").expect("a");
    let token = rendered.token_at(u32::try_from(at).expect("small")).expect("a token");
    assert_eq!(session.spelling(unit.tokens[token].sym), b"a");
}

#[test]
fn directives_inside_macro_arguments_act_as_in_gcc() {
    // The end of a file included inside the arguments ends them with an error; the tokens
    // read up to there are lost with the arguments, and the name stays.
    let source = "#define f(x) [x]\nf(a\n#include \"h.h\"\nb)\nend\n";
    let (session, unit) = preprocess_with("gnu17", source, &[("h.h", "int hdr;\n")]);
    assert_eq!(unit.text(&session), "f b ) end");
    assert!(unit.diagnostics.iter().any(|d| d.message.contains("unterminated argument list")));
    // Between the name and its `(`, the file is read, and the name is not replaced.
    let source = "#define f(x) [x]\nf\n#include \"h.h\"\n(1)\n";
    let (session, unit) = preprocess_with("gnu17", source, &[("h.h", "int hdr;\n")]);
    assert_eq!(unit.text(&session), "f int hdr ; ( 1 )");
    // The tokens of #embed are part of the arguments.
    let source = "#define f(x, y) [x|y]\nf(\n#embed \"two\"\n)\n";
    let (session, unit) = preprocess_with("c23", source, &[("two", "ab")]);
    assert_eq!(unit.text(&session), "[ 97 | 98 ]");
    // A #pragma comes out before the expansion.
    let (session, unit) = preprocess_with("gnu17", "#define f(x) [x]\nf(\n#pragma p\n1)\n", &[]);
    assert_eq!(unit.text(&session), "# pragma p [ 1 ]");
}

#[test]
fn embed_parameters_are_replaced() {
    let source = "#define P 7\n#embed \"two\" prefix(P,) suffix(,P)\n";
    let (session, unit) = preprocess_with("c23", source, &[("two", "ab")]);
    assert_eq!(unit.text(&session), "7 , 97 , 98 , 7");
}

#[test]
fn import_skips_a_file_included_before() {
    let source = "#include \"i.h\"\n#import \"i.h\"\n#import \"j.h\"\n#include \"j.h\"\n";
    let (session, unit) = preprocess_with("gnu17", source, &[("i.h", "i\n"), ("j.h", "j\n")]);
    assert_eq!(unit.text(&session), "i j");
}

fn dump(args: &[&str]) -> String {
    let mut session = Session::new();
    let source = "#define A 1\n#define F(x, y...) x  +   y /* c */ ## z\n#include \"h.h\"\n#undef A\nF(3,4)\n#define G(...) __VA_ARGS__\nA\n";
    session.add_file("/t/a.c", source);
    session.add_file("/t/h.h", "int hdr;\n");
    let mut args: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
    args.push("-undef".to_owned());
    let config = tx0_c_preprocess::Config::from_args(support::profile(), &args, "/t".as_ref());
    let unit = session.preprocess(&config, "/t/a.c".as_ref());
    let text = String::from_utf8_lossy(&unit.render(&session).text).into_owned();
    // Without the standard macros, which -undef keeps.
    text.lines().filter(|l| !l.contains("STDC")).collect::<Vec<_>>().join("\n")
}

#[test]
fn definitions_and_includes_can_be_kept_in_the_output() {
    assert_eq!(
        dump(&["-dD"]),
        "#define A 1\n#define F(x,y...) x + y ## z\nint hdr;\n#undef A\n3 + 4z\n#define G(...) __VA_ARGS__\nA"
    );
    assert_eq!(dump(&["-g3"]), dump(&["-dD"]));
    assert_eq!(dump(&["-g3", "-g2"]), "int hdr;\n3 + 4z\nA");
    assert_eq!(dump(&["-dN"]), "#define A\n#define F\nint hdr;\n#undef A\n3 + 4z\n#define G\nA");
    assert_eq!(dump(&["-dI"]), "#include \"h.h\"\nint hdr;\n3 + 4z\nA");
    assert_eq!(dump(&["-dM"]), "#define F(x,y...) x + y ## z\n#define G(...) __VA_ARGS__");
    assert_eq!(dump(&["-dD", "-dM"]), dump(&["-dM"]));
}

#[test]
fn only_the_main_file_s_tokens_are_kept_if_asked() {
    let header = "#ifndef H\n#define H\n#define TWICE(x) ((x) * 2)\n[[noreturn]] void die(const char *why);\nint helper(int);\n#endif\n";
    let other = "_Noreturn void stop(void);\nint other;\n";
    let source = "#include \"h.h\"\n#include \"o.h\"\nint main_one = TWICE(3);\n";
    let mut config = config("gnu23");
    config.main_tokens_only = true;
    for round in 0..2 {
        let mut session = Session::new();
        session.add_file("/t/main.c", source);
        session.add_file("/t/h.h", header);
        session.add_file("/t/o.h", other);
        // The second time, the headers come from the cache of a first unit.
        if round == 1 {
            session.preprocess(&config, "/t/main.c".as_ref());
        }
        let unit = session.preprocess(&config, "/t/main.c".as_ref());
        assert_eq!(unit.text(&session), "int main_one = ( ( 3 ) * 2 ) ;", "round {round}");
        let mut noreturn = unit.noreturn.clone();
        noreturn.sort();
        assert_eq!(noreturn, vec![b"die".to_vec(), b"stop".to_vec()], "round {round}");
    }
}

#[test]
fn a_fatal_error_ends_a_unit_that_keeps_only_the_main_file() {
    let mut config = config("gnu23");
    config.main_tokens_only = true;
    let mut session = Session::new();
    session.add_file("/t/main.c", "int before;\n#include \"missing.h\"\nint after;\n");
    let unit = session.preprocess(&config, "/t/main.c".as_ref());
    assert!(unit.diagnostics.iter().any(|d| d.severity == Severity::Fatal));
    assert!(!unit.text(&session).contains("after"), "{}", unit.text(&session));
}
