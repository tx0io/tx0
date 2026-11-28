mod common;

use common::example;

#[test]
fn datetime_out_of_range() {
    example(
        "datetime-out-of-range",
        r#"
import datetime
from datetime import date, time


def moments(year):
    a = datetime.datetime(2024, 13, 1)  # want "`datetime` refuses the month 13, outside 1 to 12, and raises `ValueError`"
    b = date(2023, 2, 29)  # want "`date` refuses the day 29, outside 1 to 28"
    c = time(24, 0)  # want "`time` refuses the hour 24, outside 0 to 23"
    d = date(2024, 2, 29)
    e = date(year, 2, 29)
    f = datetime.datetime(2024, 1, 31, 23, 59, 59)
    return a, b, c, d, e, f
"#,
    );
}
