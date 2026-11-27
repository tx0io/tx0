//! Macro replacement, checked against the examples of the C standard and cases GCC
//! settles.

mod support;

use support::{expand, expand_std, normalize};

#[track_caller]
fn check(source: &str, expected: &str) {
    assert_eq!(expand(source), normalize(expected), "source:\n{source}");
}

#[test]
fn standard_example_3() {
    let source = r"#define x 3
#define f(a) f(x * (a))
#undef x
#define x 2
#define g f
#define z z[0]
#define h g(~
#define m(a) a(w)
#define w 0,1
#define t(a) a
#define p() int
#define q(x) x
#define r(x,y) x ## y
#define str(x) # x
f(y+1) + f(f(z)) % t(t(g)(0) + t)(1);
g(x+(3,4)-w) | h 5) & m
(f)^m(m);
p() i[q()] = { q(1), r(2,3), r(4,), r(,5), r(,) };
char c[2][6] = { str(hello), str() };
";
    check(
        source,
        r#"f(2 * (y+1)) + f(2 * (f(2 * (z[0])))) % f(2 * (0)) + t(1);
f(2 * (2+(3,4)-0,1)) | f(2 * (~ 5)) & f(2 * (0,1))^m(0,1);
int i[] = { 1, 23, 4, 5, };
char c[2][6] = { "hello", "" };"#,
    );
}

#[test]
fn standard_example_4() {
    let source = r#"#define str(s) # s
#define xstr(s) str(s)
#define debug(s, t) printf("x" # s "= %d, x" # t "= %s", \
 x ## s, x ## t)
#define INCFILE(n) vers ## n
#define glue(a, b) a ## b
#define xglue(a, b) glue(a, b)
#define HIGHLOW "hello"
#define LOW LOW ", world"
debug(1, 2);
fputs(str(strncmp("abc\0d", "abc", '\4') // this goes away
 == 0) str(: @\n), s);
xstr(INCFILE(2).h)
glue(HIGH, LOW);
xglue(HIGH, LOW)
"#;
    check(
        source,
        r#"printf("x" "1" "= %d, x" "2" "= %s", x1, x2);
fputs("strncmp(\"abc\\0d\", \"abc\", '\\4') == 0" ": @\n", s);
"vers2.h"
"hello";
"hello" ", world""#,
    );
}

#[test]
fn standard_example_5_placemarkers() {
    check(
        "#define t(x,y,z) x ## y ## z\nint j[] = { t(1,2,3), t(,4,5), t(6,,7), t(8,9,),\n t(10,,), t(,11,), t(,,12), t(,,) };\n",
        "int j[] = { 123, 45, 67, 89, 10, 11, 12, };",
    );
}

#[test]
fn standard_example_7_variadic() {
    let source = r#"#define debug(...) fprintf(stderr, __VA_ARGS__)
#define showlist(...) puts(#__VA_ARGS__)
#define report(test, ...) ((test)?puts(#test):\
 printf(__VA_ARGS__))
debug("Flag");
debug("X = %d\n", x);
showlist(The first, second, and third items.);
report(x>y, "x is %d but y is %d", x, y);
"#;
    check(
        source,
        r#"fprintf(stderr, "Flag");
fprintf(stderr, "X = %d\n", x);
puts("The first, second, and third items.");
((x>y)?puts("x>y"): printf("x is %d but y is %d", x, y));"#,
    );
}

#[test]
fn va_opt_examples_of_c23() {
    let source = r"#define F(...) f(0 __VA_OPT__(,) __VA_ARGS__)
#define G(X, ...) f(0, X __VA_OPT__(,) __VA_ARGS__)
#define SDEF(sname, ...) S sname __VA_OPT__(= { __VA_ARGS__ })
#define EMP
F(a,b,c) F() F(EMP) G(a,b,c) G(a,) G(a) SDEF(foo); SDEF(bar, 1, 2);
#define H2(X, Y, ...) __VA_OPT__(X ## Y,) __VA_ARGS__
H2(a, b, c, d)
#define H3(X, ...) #__VA_OPT__(X##X X##X)
H3(, 0)
#define H4(X, ...) __VA_OPT__(a X ## X) ## b
H4(, 1)
#define H5A(...) __VA_OPT__()/**/__VA_OPT__()
#define H5B(X) a ## X ## b
#define H5C(X) H5B(X)
H5C(H5A())
";
    assert_eq!(
        expand_std("c23", source),
        normalize(
            r#"f(0, a, b, c) f(0) f(0) f(0, a, b, c) f(0, a) f(0, a) S foo; S bar = { 1, 2 };
ab, c, d
""
a b
ab"#
        )
    );
}

#[test]
fn rescanning_follows_the_standard() {
    check("#define f(a) a*g\n#define g(a) f(a)\nf(2)(9)\n", "2*9*g");
    check("#define a a b\na\n", "a b");
    check("#define f(x) g(x\n#define g(x) x\nf(1))\n", "1");
    check("#define AA BB\n#define BB AA\nAA BB\n", "AA BB");
    check("#define f(x) x f\nf(1)(2)\n", "1 f(2)");
    check("#define LPAREN (\n#define f(x) [x]\nf LPAREN 1)\n", "f ( 1)");
    check("#define obj(x) x\n#define fn obj\nfn(3)\n", "3");
}

#[test]
fn gnu_comma_paste_drops_the_comma_only_when_arguments_are_left_out() {
    let source = "#define G(a, ...) a , ## __VA_ARGS__ ;\nG(1) G(1,) G(1,2)\n#define H(...) h , ## __VA_ARGS__ ;\nH() H(1)\n#define e(fmt, args...) p(fmt , ## args)\ne(x) e(x, y, z)\n";
    assert_eq!(expand_std("gnu17", source), normalize("1 ; 1 , ; 1 ,2 ; h ; h ,1 ; p(x ) p(x , y, z)"));
    assert_eq!(
        expand_std("c99", "#define H(...) h , ## __VA_ARGS__ ;\nH() H(1)\n"),
        normalize("h , ; h ,1 ;")
    );
}

#[test]
fn stringizing_normalizes_whitespace_and_escapes() {
    check("#define s(x) #x\ns(  a   +\n  b  ) s() s(\"\\n\" '\\'')\n", r#""a + b" "" "\"\\n\" '\\''""#);
    check("#define s(x, ...) #__VA_ARGS__\ns(1, 2 ,3)\n", r#""2 ,3""#);
}

#[test]
fn pasting_forms_one_token_or_reports() {
    check("#define c(a, b) a ## b\nc(<, <=) c(L, 'x') c(1, e) c(-, >)\n", "<<= L'x' 1e ->");
    let (_, unit) = support::preprocess_with("gnu17", "#define c(a, b) a ## b\nc(+, -)\n", &[]);
    assert_eq!(unit.diagnostics.len(), 1);
}

#[test]
fn errors_leave_the_use_as_it_is() {
    check("#define f(x, y) x\nf(1) next\n", "f next");
    check("#define f(x) x\nf\n", "f");
}

#[test]
fn builtin_macros() {
    check("__LINE__\n#define L __LINE__\nL\n#line 100\n__LINE__\n", "1 3 100");
    check("#define f(x) x\nf(\n__LINE__\n)\n", "3");
    check("__COUNTER__ __COUNTER__ __FILE__ __FILE_NAME__\n", r#"0 1 "/t/main.c" "main.c""#);
    check("#line 7 \"x.c\"\n__FILE__ __LINE__\n", r#""x.c" 7"#);
}

#[test]
fn pragma_operator_becomes_a_directive_line() {
    let (session, unit) =
        support::preprocess_with("gnu17", "#define P _Pragma(\"omp parallel\") x\na P b\n", &[]);
    let rendered = String::from_utf8(unit.render(&session).text).expect("text");
    assert_eq!(rendered, "a\n#pragma omp parallel\nx b\n");
}

#[test]
fn macros_from_the_command_line() {
    let mut session = tx0_c_preprocess::Session::new();
    session.add_file("/t/m.c", "A B F(2)\n");
    let args: Vec<String> = ["-DA", "-DB=7", "-DF(x)=x+x", "-UB"].iter().map(|s| (*s).to_owned()).collect();
    let config = tx0_c_preprocess::Config::from_args(support::profile(), &args, "/t".as_ref());
    let unit = session.preprocess(&config, "/t/m.c".as_ref());
    assert_eq!(unit.text(&session), "1 B 2 + 2");
}

fn date_and_time(epoch: Option<&str>) -> (String, usize) {
    let mut session = tx0_c_preprocess::Session::new();
    session.add_file("/t/d.c", "__DATE__ __TIME__ __DATE__\n");
    let mut config = support::config("gnu17");
    config.source_date_epoch = epoch.map(str::to_owned);
    let unit = session.preprocess(&config, "/t/d.c".as_ref());
    (unit.text(&session), unit.diagnostics.len())
}

#[test]
fn source_date_epoch_sets_date_and_time() {
    let fixed = (r#""??? ?? ????" "??:??:??" "??? ?? ????""#.to_owned(), 0);
    assert_eq!(date_and_time(None), fixed);
    for (epoch, date, time) in [
        ("630333296", "Dec 22 1989", "12:34:56"),
        ("0", "Jan  1 1970", "00:00:00"),
        (" 007", "Jan  1 1970", "00:00:07"),
        ("951782400", "Feb 29 2000", "00:00:00"),
        ("253402300799", "Dec 31 9999", "23:59:59"),
    ] {
        let expected = format!("\"{date}\" \"{time}\" \"{date}\"");
        assert_eq!(date_and_time(Some(epoch)), (expected, 0), "{epoch}");
    }
    // Values GCC rejects are reported once.
    for epoch in ["", "AAA", "-1", "12 ", "0x10", "253402300800"] {
        assert_eq!(date_and_time(Some(epoch)), (fixed.0.clone(), 1), "{epoch}");
    }
}

#[test]
fn source_date_epoch_formats_as_gcc_does() {
    if !support::gcc::available() {
        return;
    }
    let dir = tx0_testkit::TempDir::new();
    let path = dir.path().join("d.c");
    std::fs::write(&path, "__DATE__ __TIME__\n").expect("write");
    tx0_testkit::check("source_date_epoch", 30, |g| {
        let epoch = g.int_in(0..=253_402_300_799u64).to_string();
        let args = vec![format!("{}{epoch}", support::gcc::EPOCH)];
        let theirs = support::gcc::preprocess(&args, &path, false, false).expect("gcc runs");
        let ours = date_and_time(Some(&epoch)).0;
        assert_eq!(support::gcc::tokens(&theirs)[..2], support::gcc::tokens(ours.as_bytes())[..2], "{epoch}");
    });
}
