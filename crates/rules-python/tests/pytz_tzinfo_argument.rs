mod common;

use common::example;

#[test]
fn pytz_tzinfo_argument() {
    example(
        "pytz-tzinfo-argument",
        r#"
import datetime
import pytz


def stamp():
    berlin = pytz.timezone("Europe/Berlin")
    a = datetime.datetime(2024, 5, 1, tzinfo=pytz.timezone("Europe/Berlin"))  # want "a `pytz` zone as `tzinfo` uses its local mean time, which is off by minutes"
    b = berlin.localize(datetime.datetime(2024, 5, 1))
    c = datetime.datetime(2024, 5, 1, tzinfo=datetime.timezone.utc)
    d = a.replace(tzinfo=pytz.timezone("Asia/Tokyo"))  # want "a `pytz` zone as `tzinfo`"
    e = datetime.time(12, tzinfo=(pytz.timezone("UTC")))  # want "a `pytz` zone as `tzinfo`"
    f = pytz.timezone("UTC").localize(datetime.datetime(2024, 1, 1))
    return a, b, c, d, e, f
"#,
    );
}
