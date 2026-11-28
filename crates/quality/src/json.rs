//! Building JSON values for reports and tool results.

use tx0_json::{Number, Value};

#[must_use]
pub fn obj(members: Vec<(&str, Value)>) -> Value {
    Value::Object(members.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

#[must_use]
pub fn text(s: &str) -> Value {
    Value::String(s.to_owned())
}

#[must_use]
pub fn num(n: impl Into<u64>) -> Value {
    Value::Number(Number::from(n.into()))
}

#[must_use]
pub fn count(n: usize) -> Value {
    num(u64::try_from(n).unwrap_or(u64::MAX))
}

/// A share in hundredths of a percent as a JSON number of percent, such as `12.5`.
#[must_use]
pub fn percent(hundredths: u64) -> Value {
    let text = format!("{}.{:02}", hundredths / 100, hundredths % 100);
    tx0_json::parse(&text).unwrap_or(Value::Null)
}

#[must_use]
pub fn array(items: impl IntoIterator<Item = Value>) -> Value {
    Value::Array(items.into_iter().collect())
}
