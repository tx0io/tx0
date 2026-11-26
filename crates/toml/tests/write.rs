//! The canonical writer, and reading what it wrote.

use std::fs;
use std::path::Path;

use tx0_testkit::{Gen, Rng, check, for_each_seed, snapshot};
use tx0_toml::{Date, Datetime, Offset, Table, Time, Value, parse, parse_bytes, write};

fn key(g: &mut Gen) -> String {
    if g.bool() { g.string_of(1..=3, "ab-_9") } else { g.string(0..=3) }
}

fn scalar(g: &mut Gen) -> Value {
    match g.below(5) {
        0 => Value::String(g.string(0..=8)),
        1 => Value::Integer(g.int()),
        2 => Value::Float(f64::from_bits(g.int())),
        3 => Value::Boolean(g.bool()),
        _ => Value::Datetime(datetime(g)),
    }
}

fn datetime(g: &mut Gen) -> Datetime {
    let date = Date::new(g.int_in(0..=9999), g.int_in(1..=12), g.int_in(1..=28)).unwrap();
    let nanosecond = if g.bool() { 0 } else { g.int_in(0..=999_999_999) };
    let time = Time::new(g.int_in(0..=23), g.int_in(0..=59), g.int_in(0..=60), nanosecond).unwrap();
    match g.below(4) {
        0 => Datetime::OffsetDatetime(date, time, Offset::from_minutes(g.int_in(-1439..=1439)).unwrap()),
        1 => Datetime::LocalDatetime(date, time),
        2 => Datetime::LocalDate(date),
        _ => Datetime::LocalTime(time),
    }
}

fn value(g: &mut Gen) -> Value {
    if !g.branch() {
        return scalar(g);
    }
    g.nested(|g| match g.below(3) {
        0 => Value::Array(g.vec(0..=4, value)),
        // Arrays of tables, which are written under headers.
        1 => Value::Array(g.vec(1..=3, |g| Value::Table(table(g)))),
        _ => Value::Table(table(g)),
    })
}

fn table(g: &mut Gen) -> Table {
    g.vec(0..=5, |g| (key(g), value(g))).into_iter().collect()
}

/// Equality with every NaN equal to every other, since the writer does not keep payloads.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Float(x), Value::Float(y)) => x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan()),
        (Value::Array(xs), Value::Array(ys)) => {
            xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| same(x, y))
        }
        (Value::Table(x), Value::Table(y)) => {
            x.len() == y.len() && x.iter().zip(y.iter()).all(|((kx, vx), (ky, vy))| kx == ky && same(vx, vy))
        }
        _ => a == b,
    }
}

fn under_header(value: &Value) -> bool {
    match value {
        Value::Table(_) => true,
        Value::Array(items) => !items.is_empty() && items.iter().all(|item| item.as_table().is_some()),
        _ => false,
    }
}

/// `table` with the entries of every table written under a header put in the order the
/// writer uses: plain entries first, then tables and arrays of tables.
fn canonical(table: &Table) -> Table {
    let reorder = |value: &Value| match value {
        Value::Table(inner) => Value::Table(canonical(inner)),
        Value::Array(items) if under_header(value) => {
            Value::Array(items.iter().map(|item| Value::Table(canonical(item.as_table().unwrap()))).collect())
        }
        other => other.clone(),
    };
    let (plain, headed): (Vec<_>, Vec<_>) = table.iter().partition(|(_, value)| !under_header(value));
    plain.into_iter().chain(headed).map(|(key, value)| (key.to_owned(), reorder(value))).collect()
}

#[test]
fn written_tables_read_back() {
    check("written_tables_read_back", 2_000, |g| {
        let table = g.draw(table);
        let text = write(&table);
        let read = parse(&text).unwrap_or_else(|error| panic!("{error} in\n{text}")).into_table();
        assert!(
            same(&Value::Table(read.clone()), &Value::Table(canonical(&table))),
            "read back as {read:?} from\n{text}"
        );
        assert_eq!(write(&read), text, "writing is not stable");
    });
}

#[test]
fn inline_values_read_back() {
    check("inline_values_read_back", 2_000, |g| {
        let item = g.draw(value);
        let text = format!("x = {item}");
        let read = parse(&text).unwrap_or_else(|error| panic!("{error} in\n{text}"));
        assert!(same(read.table().get("x").unwrap(), &item), "{text}");
    });
}

#[test]
fn canonical_form() {
    let text = "\
        title = 'tx0'\n\
        [[package]]\n\
        name = \"a b\"\n\
        version = 0x10\n\
        checksum = '''\nC:\\x\"'''\n\
        [package.source]\n\
        git = \"https://example.org\"\n\
        [[package]]\n\
        name = 'c'\n\
        [tool.lint]\n\
        rules = [ 'one', \"two\" , ]\n\
        empty = {}\n\
        [tool.'z.y']\n\
        [tool.deep.deeper]\n\
        when = 1979-05-27 07:32:00.5000-07:00\n\
        ratio = 1e2\n\
        tiny = -0.000_001\n\
        big = 1.5e300\n\
        mixed = [ 1, { a = 1.0, \"\" = nan }, [], [{}] ]\n\
        x.y = \"\\u0001\\t\\u007f\"\n\
        [after]\n";
    let document = parse(text).unwrap();
    snapshot("canonical", &write(document.table()));
}

#[test]
fn empty_table_writes_nothing() {
    assert_eq!(write(&Table::new()), "");
}

/// Documents of the suite and generated ones with a few bytes changed. Whatever the parser
/// accepts must write and read back to the same value.
#[test]
fn damaged_input_never_panics() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/toml-test/valid");
    let mut documents = Vec::new();
    let mut pending = vec![dir];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "toml") {
                documents.push(fs::read(&path).unwrap());
            }
        }
    }
    documents.sort();
    for_each_seed(20_000, |seed| {
        let mut rng = Rng::new(seed);
        let mut bytes = if rng.chance(1, 2) {
            rng.pick(&documents).clone()
        } else {
            write(&table(&mut Gen::from_seed(rng.next_u64()))).into_bytes()
        };
        for _ in 0..=rng.below(4) {
            let at = if bytes.is_empty() { 0 } else { rng.index(bytes.len()) };
            let byte = *rng.pick(b"[]{}=.,#\"'\\\n\r\t 0_:-+eEtfxbo\x00\x7f\xc3");
            match rng.below(3) {
                0 if !bytes.is_empty() => bytes[at] = byte,
                1 if !bytes.is_empty() => {
                    bytes.remove(at);
                }
                _ => bytes.insert(at, byte),
            }
        }
        if let Ok(document) = parse_bytes(&bytes) {
            let text = write(document.table());
            let again = parse(&text).unwrap_or_else(|error| panic!("{error} in\n{text}"));
            assert!(same(&Value::Table(again.into_table()), &Value::Table(canonical(document.table()))));
        }
    });
}
