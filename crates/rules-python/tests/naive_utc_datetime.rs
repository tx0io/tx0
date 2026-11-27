mod common;

use common::example;

#[test]
fn naive_utc_datetime() {
    example(
        "naive-utc-datetime",
        r#"
import datetime
from datetime import datetime as dt, timezone


def stamps(ts):
    a = datetime.datetime.utcnow()  # want "`datetime.utcnow` returns UTC time in a datetime that says it has no time zone"
    b = dt.utcfromtimestamp(ts)  # want "`datetime.utcfromtimestamp` returns UTC time"
    c = dt.now(timezone.utc)
    return a, b, c
"#,
    );
}
