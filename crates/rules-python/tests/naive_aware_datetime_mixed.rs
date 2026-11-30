mod common;

use common::example;

#[test]
fn naive_aware_datetime_mixed() {
    example(
        "naive-aware-datetime-mixed",
        r#"
from datetime import datetime, timedelta, timezone

def expired(token):
    expires_at = datetime.now(timezone.utc) + timedelta(hours=1)
    started = datetime(2024, 1, 1, tzinfo=timezone.utc)
    if datetime.now() > expires_at:  # want "this orders a datetime with a time zone and one without"
        return True
    age = datetime.utcnow() - started  # want "this subtracts a datetime with a time zone and one without"
    same = datetime.fromtimestamp(token.ts) == started  # want "a datetime with a time zone is never equal to one without"
    late = datetime.now().replace(tzinfo=timezone.utc) < expires_at
    local = datetime.now(timezone.utc).astimezone(None) < expires_at
    old = datetime(2020, 1, 1) < datetime.now()
    utc = datetime.fromtimestamp(token.ts, timezone.utc) < started
    other = token.created < expires_at
    return age, same, late, local, old, utc, other

def naive_both():
    a = datetime.now()
    b = a - timedelta(days=1)
    return a - b, datetime.now(None) < a, datetime(2020, 1, 1, 0, 0, 0, 0, None) < b

def unknown(event, stamp):
    when = datetime.now(timezone.utc)
    if stamp:
        when = datetime.now()
    seconds = datetime.now() - datetime.fromtimestamp(stamp, tz=None)
    return when < datetime.now(), event.at - datetime.now(timezone.utc), seconds
"#,
    );
}
