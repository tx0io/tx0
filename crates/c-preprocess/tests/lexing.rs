//! What the standard and the options change in lexing: trigraphs, extended identifiers,
//! `$`, `//` comments in system headers, and the spelling of digraphs in C89.

mod support;

use std::fmt::Write as _;
use std::fs;

use support::{config, gcc, normalize, preprocess_with};
use tx0_c_preprocess::{Config, Session, Severity};
use tx0_testkit::{Gen, TempDir, check};

const TRIGRAPHS: &[(&str, char)] = &[
    ("??=", '#'),
    ("??(", '['),
    ("??)", ']'),
    ("??<", '{'),
    ("??>", '}'),
    ("??!", '|'),
    ("??'", '^'),
    ("??-", '~'),
    ("??/", '\\'),
];

/// Text over trigraphs and the characters around them, in and out of literals, comments
/// and directives.
fn trigraph_text(g: &mut Gen) -> String {
    let mut text = String::from("??=define X ??( 1 ??) __LINE__\n");
    for _ in 0..g.int_in(1..=40usize) {
        let piece = match g.below(6) {
            0 | 1 => g.pick(TRIGRAPHS).0,
            2 => "??/\n",
            _ => {
                g.pick(&["?", "x", "X", "1", " ", "\n", "\"", "'", "/*", "*/", "//", "#", "__LINE__", "\\\n"])
            }
        };
        text.push_str(piece);
    }
    text.push('\n');
    text
}

fn replace_trigraphs(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(&(_, c)) = TRIGRAPHS.iter().find(|(t, _)| rest.starts_with(t)) {
            out.push(c);
            rest = &rest[3..];
        } else {
            let c = rest.chars().next().unwrap_or_default();
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// Text without line splices: a backslash, maybe blanks, and a line break.
fn without_splices(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() {
        let blanks = text[i + 1..].iter().take_while(|&&b| b == b' ' || b == b'\t').count();
        if text[i] == b'\\' && text.get(i + 1 + blanks) == Some(&b'\n') {
            i += blanks + 2;
        } else {
            out.push(text[i]);
            i += 1;
        }
    }
    out
}

#[test]
fn trigraphs_read_as_the_characters_they_stand_for_and_keep_their_places() {
    let with_gcc = gcc::available();
    let dir = TempDir::new();
    let mut compared = 0;
    check("trigraphs", 200, |g| {
        let text = g.draw(trigraph_text);
        let (session, unit) = preprocess_with("c99", &text, &[]);
        let (model_session, model) = preprocess_with("c99", &replace_trigraphs(&text), &[]);
        assert_eq!(unit.text(&session), model.text(&model_session), "tokens");
        // A token read from the file covers bytes that read as its spelling.
        for (k, t) in unit.tokens.iter().enumerate() {
            let spelling = unit.spelling(&session, k);
            let Some(file) = spelling.file else { continue };
            let range = spelling.range.start as usize..spelling.range.end as usize;
            let raw = &session.file_text(file)[range];
            let read = without_splices(replace_trigraphs(&String::from_utf8_lossy(raw)).as_bytes());
            assert_eq!(read, session.spelling(t.sym), "token {k}");
        }
        if with_gcc {
            let path = dir.path().join("t.c");
            fs::write(&path, &text).expect("write");
            if let Some(theirs) = gcc::preprocess(&["-std=c99".to_owned()], &path, false, false) {
                compared += 1;
                let ours = unit.render(&session);
                assert_eq!(gcc::tokens(&ours.text), gcc::tokens(&theirs), "differs from gcc:\n{text}");
            }
        }
    });
    if with_gcc {
        println!("{compared} cases compared with gcc");
    }
}

#[test]
fn trigraphs_follow_the_standard_and_the_option() {
    let source = "??=define X ??(??)\nX \"??/\"\" ???-\n";
    assert_eq!(support::expand_std("c89", source), normalize("[] \"\\\"\" ?~"));
    assert_eq!(support::expand_std("c17", source), normalize("[] \"\\\"\" ?~"));
    let (session, unit) = preprocess_with("gnu17", source, &[]);
    assert_eq!(unit.text(&session), normalize("??= define X ??( ??) X \"??/\"\" ???-"));
    let warnings = unit.diagnostics.iter().filter(|d| d.severity == Severity::Warning).count();
    assert_eq!(warnings, 5);
    assert_eq!(support::expand_std("c23", "??-x\n"), normalize("??-x"));
    let mut session = Session::new();
    session.add_file("/t/a.c", "??-x /* ??= */\n");
    let args = vec!["-std=gnu23".to_owned(), "-trigraphs".to_owned()];
    let config = Config::from_args(support::profile(), &args, "/t".as_ref());
    let unit = session.preprocess(&config, "/t/a.c".as_ref());
    assert_eq!(unit.text(&session), "~ x");
    assert!(unit.diagnostics.is_empty());
}

/// The character `c` written in one of the ways an identifier may contain it.
fn spell(g: &mut Gen, c: char) -> String {
    let code = u32::from(c);
    match g.below(4) {
        0 => c.to_string(),
        1 if code <= 0xFFFF => format!("\\u{code:04x}"),
        2 if code <= 0xFFFF => format!("\\u{code:04X}"),
        _ => format!("\\U{code:08x}"),
    }
}

fn spell_name(g: &mut Gen, name: &[char]) -> String {
    name.iter().map(|&c| if c.is_ascii() { c.to_string() } else { spell(g, c) }).collect()
}

/// GCC's spelling of an identifier: each character outside ASCII as `\U` and eight digits.
fn canonical(name: &[char]) -> String {
    name.iter()
        .map(|&c| if c.is_ascii() { c.to_string() } else { format!("\\U{:08x}", u32::from(c)) })
        .collect()
}

#[test]
fn every_spelling_of_an_extended_identifier_names_the_same_macro() {
    let with_gcc = gcc::available();
    let dir = TempDir::new();
    let mut compared = 0;
    check("extended_identifiers", 200, |g| {
        let name: Vec<char> = g.draw(|g| {
            let mut name = vec![*g.pick(&['a', '_', 'Z'])];
            name.extend(g.vec(1..=3, |g| *g.pick(&['Á', 'é', 'Ω', 'ж', '€', '𝒳', 'q', '1'])));
            name
        });
        let mut source = String::new();
        let _ = writeln!(source, "#define {} 1", spell_name(g, &name));
        let _ = writeln!(source, "#define f({}) {} + 1", spell_name(g, &name), spell_name(g, &name));
        let _ = writeln!(source, "#if defined({}) && defined {}", spell_name(g, &name), spell_name(g, &name));
        let _ = writeln!(source, "yes {} f(2)", spell_name(g, &name));
        source.push_str("#endif\n#define s(x) #x\n#define c(a, b) a ## b\n");
        let written = spell_name(g, &name);
        let tail = spell_name(g, &name[1..]);
        let other = [&name[..], &['z']].concat();
        let _ = writeln!(source, "s({written}) c(p, {tail}) {}", spell_name(g, &other));
        let (session, unit) = preprocess_with("c11", &source, &[]);
        let expected = format!("yes 1 2 + 1 \"{written}\" p{} {}", canonical(&name[1..]), canonical(&other));
        assert_eq!(unit.text(&session), expected, "{source}");
        if with_gcc {
            let path = dir.path().join("u.c");
            fs::write(&path, &source).expect("write");
            if let Some(theirs) = gcc::preprocess(&["-std=c11".to_owned()], &path, false, false) {
                compared += 1;
                let ours = unit.render(&session);
                assert_eq!(gcc::tokens(&ours.text), gcc::tokens(&theirs), "differs from gcc:\n{source}");
                // GCC prints identifiers in the same spelling.
                assert!(String::from_utf8_lossy(&theirs).contains(&canonical(&other)));
            }
        }
    });
    if with_gcc {
        println!("{compared} cases compared with gcc");
    }
}

#[test]
fn identifiers_are_not_extended_in_c89() {
    let source = "#define a b(\n#define b(x) q\nint a\\u00aa); int aª);\n";
    assert_eq!(support::expand_std("c89", source), "int q ; int q ;");
    assert_eq!(support::expand_std("c99", "x\u{20ac}y \u{a0}z\n"), "x\\U000020acy \u{a0} z");
}

#[test]
fn dollars_in_identifiers_can_be_turned_off() {
    let mut session = Session::new();
    session.add_file("/t/a.c", "#define a 1\na$b $\n");
    let args = vec!["-fno-dollars-in-identifiers".to_owned()];
    let config = Config::from_args(support::profile(), &args, "/t".as_ref());
    let unit = session.preprocess(&config, "/t/a.c".as_ref());
    assert_eq!(unit.text(&session), "1 $ b $");
    assert_eq!(support::expand("#define a 1\na$b\n"), "a$b");
}

#[test]
fn system_headers_may_have_line_comments_in_c89() {
    let mut session = Session::new();
    session.add_file("/t/main.c", "#include <sys.h>\n#include \"user.h\"\n#include \"marked.h\"\n");
    session.add_file("/s/sys.h", "a // comment\n#include \"beside.h\"\n");
    session.add_file("/s/beside.h", "b // comment\n");
    session.add_file("/t/user.h", "c\n#pragma GCC system_header\n// comment\nd // comment\n");
    session.add_file("/t/marked.h", "e // x\n# 1 \"marked.h\" 3\nf // comment\n");
    let mut config = config("c89");
    config.no_std_inc = true;
    config.system_dirs.push("/s".into());
    let unit = session.preprocess(&config, "/t/main.c".as_ref());
    assert_eq!(unit.text(&session), "a b c d e / / x f");
    // In the main file, the pragma does nothing.
    let (session, unit) = preprocess_with("c89", "#pragma GCC system_header\nx // y\n", &[]);
    assert_eq!(unit.text(&session), "x / / y");
}

#[test]
fn digraphs_of_c94_are_two_tokens_in_c89() {
    let (session, unit) = preprocess_with("c89", "a %> b <: c\n", &[]);
    assert_eq!(unit.tokens.len(), 7);
    assert_eq!(String::from_utf8_lossy(&unit.render(&session).text), "a %> b <: c\n");
    let (session, unit) = preprocess_with("c99", "a %> b\n", &[]);
    assert_eq!(unit.tokens.len(), 3);
    assert_eq!(String::from_utf8_lossy(&unit.render(&session).text), "a %> b\n");
}

#[test]
fn line_numbers_wrap_at_32_bits() {
    let (session, unit) =
        preprocess_with("gnu17", "#line 4294967296\n__LINE__\n#line 9223372036854775807\nx\n", &[]);
    assert_eq!(unit.text(&session), "0 x");
    assert_eq!(unit.presumed_line(&session, 1).map(|(_, line)| line), Some(u32::MAX));
    assert_eq!(unit.diagnostics.len(), 2);
}

#[test]
fn a_kept_directive_is_on_the_line_of_its_hash() {
    let (session, unit) = preprocess_with("gnu17", "#define p two\n#pragma one \\\n  p \\\n  three\n", &[]);
    let lines: Vec<u32> =
        (0..unit.tokens.len()).filter_map(|k| unit.presumed_line(&session, k)).map(|(_, l)| l).collect();
    assert_eq!(lines, vec![2; 5]);
}
