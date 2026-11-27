//! The value and date-time types as a program uses them, without parsing a document.

use tx0_toml::{Date, Datetime, ErrorKind, Offset, Table, Time, Value};

#[test]
fn values_answer_only_for_their_own_type() {
    let date = Datetime::LocalDate(Date::new(2026, 2, 28).unwrap());
    let values: Vec<(Value, &str)> = vec![
        (Value::from("s"), "string"),
        (Value::from(String::from("s")), "string"),
        (Value::from(7i64), "integer"),
        (Value::from(1.5f64), "float"),
        (Value::from(true), "boolean"),
        (Value::from(date), "local date"),
        (Value::from(vec![Value::from(1i64)]), "array"),
        (Value::from(Table::new()), "table"),
    ];
    for (value, name) in &values {
        assert_eq!(value.type_name(), *name);
        let answers = [
            value.as_str().is_some(),
            value.as_integer().is_some(),
            value.as_float().is_some(),
            value.as_bool().is_some(),
            value.as_datetime().is_some(),
            value.as_array().is_some(),
            value.as_table().is_some(),
        ];
        assert_eq!(answers.iter().filter(|a| **a).count(), 1, "{name}");
    }
    assert_eq!(values[2].0.as_integer(), Some(7));
    assert_eq!(values[3].0.as_float(), Some(1.5));
    assert_eq!(values[4].0.as_bool(), Some(true));
    assert_eq!(values[5].0.as_datetime(), Some(date));
    assert_eq!(values[6].0.as_array().map(<[Value]>::len), Some(1));
    assert_eq!(values[0].0.to_string(), "\"s\"");
    assert_eq!(values[6].0.to_string(), "[1]");
}

#[test]
fn tables_keep_insertion_order_and_look_up_by_key() {
    let mut table = Table::new();
    assert!(table.is_empty());
    assert_eq!(table.insert("b", 1i64), None);
    assert_eq!(table.insert("a", 2i64), None);
    assert_eq!(table.insert("c", "x"), None);
    assert_eq!(table.insert("b", 3i64), Some(Value::Integer(1)), "an existing key keeps its place");
    assert_eq!(table.len(), 3);
    let keys: Vec<&str> = table.iter().map(|(k, _)| k).collect();
    assert_eq!(keys, ["b", "a", "c"]);
    assert_eq!(table.entries()[0], ("b".to_owned(), Value::Integer(3)));
    assert!(table.contains_key("a") && !table.contains_key("z"));
    assert_eq!(table.get("z"), None);
    *table.get_mut("a").unwrap() = Value::from(false);
    assert_eq!(table.get("a"), Some(&Value::Boolean(false)));
    assert!(table.get_mut("z").is_none());
    assert_eq!(format!("{table:?}"), "{\"b\": Integer(3), \"a\": Boolean(false), \"c\": String(\"x\")}");

    let collected: Table = [("x", 1i64), ("y", 2), ("x", 3)].into_iter().collect();
    assert_eq!(collected.len(), 2);
    assert_eq!(collected.get("x"), Some(&Value::Integer(3)));
    let reordered: Table = [("y", 2i64), ("x", 3)].into_iter().collect();
    assert_ne!(collected, reordered, "equal tables have their entries in the same order");
}

#[test]
fn dates_times_and_offsets_check_their_parts() {
    let date = Date::new(2024, 2, 29).unwrap();
    assert_eq!((date.year(), date.month(), date.day()), (2024, 2, 29));
    for (year, month, day) in
        [(2023, 2, 29), (1900, 2, 29), (2024, 4, 31), (2024, 13, 1), (2024, 0, 1), (10_000, 1, 1)]
    {
        assert!(Date::new(year, month, day).is_none(), "{year}-{month}-{day}");
    }
    assert!(Date::new(2000, 2, 29).is_some() && Date::new(2024, 12, 31).is_some());

    let time = Time::new(23, 59, 60, 5).unwrap();
    assert_eq!((time.hour(), time.minute(), time.second(), time.nanosecond()), (23, 59, 60, 5));
    for (h, m, s, n) in [(24, 0, 0, 0), (0, 60, 0, 0), (0, 0, 61, 0), (0, 0, 0, 1_000_000_000)] {
        assert!(Time::new(h, m, s, n).is_none());
    }

    assert_eq!(Offset::from_minutes(-90).unwrap().minutes(), -90);
    assert!(Offset::from_minutes(24 * 60).is_none() && Offset::from_minutes(-24 * 60).is_none());
    assert_eq!(Offset::UTC.to_string(), "Z");
    assert_eq!(Offset::from_minutes(-90).unwrap().to_string(), "-01:30");
    assert_eq!(Offset::from_minutes(345).unwrap().to_string(), "+05:45");
}

#[test]
fn datetimes_show_and_give_their_parts() {
    let date = Date::new(1979, 5, 27).unwrap();
    let time = Time::new(7, 32, 0, 120_000_000).unwrap();
    let offset = Offset::from_minutes(60).unwrap();
    let cases = [
        (Datetime::OffsetDatetime(date, time, offset), "1979-05-27T07:32:00.12+01:00", "offset date-time"),
        (Datetime::LocalDatetime(date, time), "1979-05-27T07:32:00.12", "local date-time"),
        (Datetime::LocalDate(date), "1979-05-27", "local date"),
        (Datetime::LocalTime(time), "07:32:00.12", "local time"),
    ];
    for (datetime, text, name) in cases {
        assert_eq!(datetime.to_string(), text);
        assert_eq!(text.parse::<Datetime>().unwrap(), datetime);
        assert_eq!(Value::from(datetime).type_name(), name);
    }
    let [moment, local, day, clock] = cases.map(|(d, ..)| d);
    assert_eq!((moment.date(), moment.time(), moment.offset()), (Some(date), Some(time), Some(offset)));
    assert_eq!((local.offset(), day.time(), clock.date()), (None, None, None));
    assert_eq!(day.date(), Some(date));
    assert_eq!(clock.time(), Some(time));
    assert_eq!("07:32:00".parse::<Datetime>().unwrap().to_string(), "07:32:00");
    assert_eq!("1979-05-27t07:32:00z".parse::<Datetime>().unwrap(), "1979-05-27T07:32:00Z".parse().unwrap());
    assert_eq!(
        "1979-05-27 07:32:00.1234567891".parse::<Datetime>().unwrap().time().unwrap().nanosecond(),
        123_456_789
    );
}

#[test]
fn malformed_datetimes_say_what_is_wrong_and_where() {
    for (text, message, column) in [
        ("1979-13-01", "the month must be between 01 and 12", 6),
        ("1979-02-30", "the month has no such day", 9),
        ("1979-02", "expected a date of the form YYYY-MM-DD", 8),
        ("19790227", "expected a date of the form YYYY-MM-DD", 5),
        ("24:00:00", "the hour must be between 00 and 23", 1),
        ("23:60:00", "the minute must be between 00 and 59", 4),
        ("23:59:61", "the second must be between 00 and 60", 7),
        ("23:59", "expected a time of the form HH:MM:SS", 6),
        ("23:59:00.", "expected digits after the decimal point", 10),
        ("1979-05-27Z", "a local date cannot have an offset", 11),
        ("07:32:00+01:00", "a local time cannot have an offset", 9),
        ("1979-05-27T07:32:00+24:00", "the offset must be less than 24 hours", 21),
        ("1979-05-27T07:32:00+0100", "expected an offset of the form +HH:MM", 23),
        ("1979-05-27T07:32:00 x", "unexpected characters after the date-time", 20),
    ] {
        let error = text.parse::<Datetime>().unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidDatetime, "{text}");
        let shown = error.to_string();
        assert!(shown.contains(message), "{text}: {shown}");
        assert!(shown.contains(&format!("column {column}")), "{text}: {shown}");
    }
}
