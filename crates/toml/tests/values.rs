//! Values, positions and limits.

use tx0_toml::{Date, Datetime, ErrorKind, MAX_DEPTH, Offset, Position, Time, Value, parse, parse_bytes};

/// The value of `x` in `x = <text>`.
fn value(text: &str) -> Value {
    let document = parse(&format!("x = {text}")).unwrap_or_else(|error| panic!("{text:?}: {error}"));
    document.table().get("x").unwrap().clone()
}

fn error(text: &str) -> ErrorKind {
    match parse(&format!("x = {text}")) {
        Ok(document) => panic!("accepted {text:?} as {:?}", document.table()),
        Err(error) => error.kind(),
    }
}

fn string(text: &str) -> String {
    value(text).as_str().unwrap().to_owned()
}

#[test]
fn strings() {
    assert_eq!(string(r#""tab\there \"quoted\" \\ \u00e9 \U0001F600""#), "tab\there \"quoted\" \\ é 😀");
    assert_eq!(string(r"'C:\path\no escapes'"), r"C:\path\no escapes");
    assert_eq!(string("\"\"\"\nfirst\r\nsecond\"\"\""), "first\nsecond");
    assert_eq!(string("\"\"\"a \\\n    \t\n  b\"\"\""), "a b");
    assert_eq!(string("\"\"\"a \\   \r\n  b\"\"\""), "a b");
    assert_eq!(string("\"\"\"\"two\"\" quotes\"\"\"\"\""), "\"two\"\" quotes\"\"");
    assert_eq!(string("'''\n'one' ''two'' '''''"), "'one' ''two'' ''");
    assert_eq!(string("\"tab\tok\""), "tab\tok");
    assert_eq!(error(r#""\x41""#), ErrorKind::InvalidEscape);
    assert_eq!(error(r#""\e""#), ErrorKind::InvalidEscape);
    assert_eq!(error(r#""\ud800""#), ErrorKind::InvalidEscape);
    assert_eq!(error(r#""\U00110000""#), ErrorKind::InvalidEscape);
    assert_eq!(error("\"\"\"a \\ b\"\"\""), ErrorKind::InvalidEscape);
    assert_eq!(error("\"a\u{1}\""), ErrorKind::ControlCharacter);
    assert_eq!(error("'a\u{7f}'"), ErrorKind::ControlCharacter);
    assert_eq!(error("\"\"\"a\rb\"\"\""), ErrorKind::ControlCharacter);
    assert_eq!(error("\"a\nb\""), ErrorKind::UnexpectedCharacter);
    assert_eq!(error("\"\"\"six\"\"\"\"\"\""), ErrorKind::UnexpectedCharacter);
    assert_eq!(error("'''open"), ErrorKind::UnexpectedEnd);
}

#[test]
fn integers() {
    let cases = [
        ("0", 0),
        ("+0", 0),
        ("-0", 0),
        ("1_000", 1000),
        ("9223372036854775807", i64::MAX),
        ("-9223372036854775808", i64::MIN),
        ("0x7FFF_ffff_ffff_ffff", i64::MAX),
        ("0x00ff", 255),
        ("0o755", 493),
        ("0b1101", 13),
    ];
    for (text, expected) in cases {
        assert_eq!(value(text), Value::Integer(expected), "{text}");
    }
    assert_eq!(error("9223372036854775808"), ErrorKind::OutOfRange);
    assert_eq!(error("-9223372036854775809"), ErrorKind::OutOfRange);
    assert_eq!(error("0x8000000000000000"), ErrorKind::OutOfRange);
    assert_eq!(error("99999999999999999999999"), ErrorKind::OutOfRange);
    assert_eq!(error("_1"), ErrorKind::UnexpectedCharacter);
    for text in ["01", "1__0", "1_", "0x", "0X1", "-0x1", "0b2", "1e", "--1", "0_1"] {
        assert_eq!(error(text), ErrorKind::InvalidNumber, "{text}");
    }
}

#[test]
fn floats() {
    let cases = [
        ("1.5", 1.5),
        ("-0.0", -0.0),
        ("1e3", 1000.0),
        ("1E-2", 0.01),
        ("6.626e-34", 6.626e-34),
        ("1_0.2_5e0_1", 102.5),
        ("+inf", f64::INFINITY),
        ("-inf", f64::NEG_INFINITY),
        ("5e-324", 5e-324),
    ];
    for (text, expected) in cases {
        let found = value(text).as_float().unwrap();
        assert_eq!(found.to_bits(), expected.to_bits(), "{text}");
    }
    assert!(value("nan").as_float().unwrap().is_nan());
    assert!(value("-nan").as_float().unwrap().is_nan());
    assert_eq!(error("1e400"), ErrorKind::OutOfRange);
    for text in [".5", "5.", "1.e2", "1e2.0", "01.0", "1._0", "1.0_", "1e_1"] {
        assert_eq!(error(text), ErrorKind::InvalidNumber, "{text}");
    }
    for text in ["Inf", "NaN", "infinity", "in"] {
        assert_eq!(error(text), ErrorKind::UnexpectedCharacter, "{text}");
    }
}

#[test]
fn datetimes() {
    let date = Date::new(1979, 5, 27).unwrap();
    let time = Time::new(7, 32, 0, 999_999_000).unwrap();
    let cases = [
        ("1979-05-27T07:32:00.999999Z", Datetime::OffsetDatetime(date, time, Offset::UTC)),
        ("1979-05-27 07:32:00.999999-00:00", Datetime::OffsetDatetime(date, time, Offset::UTC)),
        (
            "1979-05-27t07:32:00.999999+05:30",
            Datetime::OffsetDatetime(date, time, Offset::from_minutes(330).unwrap()),
        ),
        ("1979-05-27T07:32:00.999999", Datetime::LocalDatetime(date, time)),
        ("1979-05-27", Datetime::LocalDate(date)),
        ("07:32:00.999999", Datetime::LocalTime(time)),
        // Digits beyond nanoseconds are dropped, not rounded.
        ("07:32:00.9999990009", Datetime::LocalTime(time)),
    ];
    for (text, expected) in cases {
        assert_eq!(value(text), Value::Datetime(expected), "{text}");
        assert_eq!(text.parse::<Datetime>(), Ok(expected), "{text}");
    }
    assert_eq!(value("2016-12-31T23:59:60Z").as_datetime().unwrap().time().unwrap().second(), 60);
    assert_eq!(value("2000-02-29").as_datetime().unwrap().date(), Date::new(2000, 2, 29));
    let shown = Datetime::OffsetDatetime(
        date,
        Time::new(7, 32, 0, 500_000_000).unwrap(),
        Offset::from_minutes(-90).unwrap(),
    );
    assert_eq!(shown.to_string(), "1979-05-27T07:32:00.5-01:30");
    assert_eq!(Datetime::LocalTime(Time::new(1, 2, 3, 0).unwrap()).to_string(), "01:02:03");
    for text in [
        "1900-02-29",
        "2001-04-31",
        "2001-00-01",
        "2001-01-01T24:00:00",
        "2001-01-01T00:00:61",
        "2001-01-01T00:00",
        "2001-01-01T00:00:00+24:00",
        "2001-01-01T00:00:00.",
        "2001-01-01Z",
        "00:00:00Z",
        "2001-1-01",
        "10000-01-01",
    ] {
        assert_eq!(error(text), ErrorKind::InvalidDatetime, "{text}");
        assert!(text.parse::<Datetime>().is_err(), "{text}");
    }
    // After a date, a space only continues the value if a time follows.
    assert_eq!(value("1979-05-27 # a date"), Value::Datetime(Datetime::LocalDate(date)));
    assert_eq!(Date::new(1900, 2, 29), None);
    assert_eq!(Time::new(0, 60, 0, 0), None);
    assert_eq!(Offset::from_minutes(24 * 60), None);
}

#[test]
fn arrays_and_inline_tables() {
    let array = value("[\n  1, # one\n  'two',\n  [3.0],\n  { four = 4 },\n]");
    assert_eq!(array.as_array().unwrap().len(), 4);
    assert_eq!(value("[ ]"), Value::Array(Vec::new()));
    assert_eq!(error("[1 2]"), ErrorKind::UnexpectedCharacter);
    assert_eq!(error("[,]"), ErrorKind::UnexpectedCharacter);
    assert_eq!(error("[1,,]"), ErrorKind::UnexpectedCharacter);
    assert_eq!(error("{ a = 1, }"), ErrorKind::UnexpectedCharacter);
    assert_eq!(error("{ a = 1\n}"), ErrorKind::UnexpectedCharacter);
    assert_eq!(error("{ a = 1"), ErrorKind::UnexpectedEnd);
}

#[test]
fn documents_keep_the_order_of_keys() {
    let document = parse("z = 1\na = 2\n[m]\nk = 3\n[b]\n").unwrap();
    let keys: Vec<&str> = document.table().iter().map(|(key, _)| key).collect();
    assert_eq!(keys, ["z", "a", "m", "b"]);
}

#[test]
fn lines_and_encodings() {
    assert!(parse("").unwrap().table().is_empty());
    assert!(parse("\u{feff}a = 1").is_ok());
    assert_eq!(parse("\u{feff}\u{feff}a = 1").unwrap_err().kind(), ErrorKind::UnexpectedCharacter);
    assert!(parse_bytes(b"\xef\xbb\xbfa = 1\r\n# comment\r\n").is_ok());
    assert_eq!(parse("a = 1\r").unwrap_err().kind(), ErrorKind::ControlCharacter);
    assert_eq!(parse("a = 1 # \u{0}").unwrap_err().kind(), ErrorKind::ControlCharacter);
    assert_eq!(parse("a = 1 b = 2").unwrap_err().kind(), ErrorKind::UnexpectedCharacter);
    assert_eq!(parse("a\n= 1").unwrap_err().kind(), ErrorKind::UnexpectedCharacter);
    assert_eq!(parse("[a]b = 1").unwrap_err().kind(), ErrorKind::UnexpectedCharacter);
    assert_eq!(parse("[ [a]]").unwrap_err().kind(), ErrorKind::UnexpectedCharacter);
    assert_eq!(parse("[[a] ]").unwrap_err().kind(), ErrorKind::UnexpectedCharacter);
    let error = parse_bytes(b"a = 1\nb = \"\xff\"").unwrap_err();
    assert_eq!(
        (error.kind(), error.position()),
        (ErrorKind::InvalidUtf8, Some(Position { line: 2, column: 6 }))
    );
}

#[test]
fn positions_count_characters() {
    let error = parse("# ünïcödé\n\"ключ\" = 1 x").unwrap_err();
    assert_eq!(error.position(), Some(Position { line: 2, column: 12 }));
    assert_eq!(error.to_string(), "expected the end of the line, found `x` at line 2, column 12");
}

#[test]
fn depth_is_bounded() {
    let nested = |depth: usize| format!("x = {}{}", "[".repeat(depth), "]".repeat(depth));
    assert!(parse(&nested(MAX_DEPTH)).is_ok());
    assert_eq!(parse(&nested(MAX_DEPTH + 1)).unwrap_err().kind(), ErrorKind::TooDeep);
    let header = |depth: usize| format!("[{}]", vec!["a"; depth].join("."));
    assert!(parse(&header(MAX_DEPTH)).is_ok());
    assert_eq!(parse(&header(MAX_DEPTH + 1)).unwrap_err().kind(), ErrorKind::TooDeep);
    let dotted = |depth: usize| format!("{} = 1", vec!["a"; depth].join("."));
    assert!(parse(&dotted(MAX_DEPTH + 1)).is_ok());
    assert_eq!(parse(&dotted(MAX_DEPTH + 2)).unwrap_err().kind(), ErrorKind::TooDeep);
    // An array of tables adds a level for the array and one for its element.
    let array = |depth: usize| format!("[[{}]]", vec!["a"; depth].join("."));
    assert!(parse(&array(MAX_DEPTH - 1)).is_ok());
    assert_eq!(parse(&array(MAX_DEPTH)).unwrap_err().kind(), ErrorKind::TooDeep);
    for hostile in ["x = ".to_owned() + &"[".repeat(1_000_000), "x = ".to_owned() + &"{a=".repeat(1_000_000)]
    {
        assert_eq!(parse(&hostile).unwrap_err().kind(), ErrorKind::TooDeep);
    }
    assert_eq!(parse(&(vec!["a"; 1_000_000].join(".") + " = 1")).unwrap_err().kind(), ErrorKind::TooDeep);
}

fn lines(n: usize, line: impl Fn(usize) -> String) -> String {
    let mut out = String::new();
    for i in 0..n {
        out.push_str(&line(i));
    }
    out
}

/// Inputs that a parser with quadratic behaviour somewhere would not finish in time.
#[test]
fn large_inputs() {
    let n = 200_000;
    let first = |text: &str| parse(text).unwrap().table().iter().next().unwrap().1.clone();
    let keys = lines(n, |i| format!("k{i} = {i}\n"));
    assert_eq!(parse(&keys).unwrap().table().len(), n);
    let line = format!("x = [{}]", vec!["1"; n].join(","));
    assert_eq!(first(&line).as_array().unwrap().len(), n);
    let tables = lines(n, |i| format!("[[t]]\na.b = {i}\n"));
    assert_eq!(first(&tables).as_array().unwrap().len(), n);
    let sections = lines(n, |i| format!("[s.t{i}]\n"));
    assert_eq!(first(&sections).as_table().unwrap().len(), n);
    let long = format!("x = \"{}\"", "é".repeat(4 * n));
    assert_eq!(first(&long).as_str().unwrap().len(), 8 * n);
    let duplicate = format!("{keys}k{} = 0", n - 1);
    assert_eq!(parse(&duplicate).unwrap_err().position().unwrap().line, n + 1);
}
