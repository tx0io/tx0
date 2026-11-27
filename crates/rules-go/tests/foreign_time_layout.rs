mod common;

use common::example;

#[test]
fn foreign_time_layout() {
    example(
        "foreign-time-layout",
        r#"package p

import "time"

const stamp = "yyyy-MM-dd"

func f(t time.Time, s string) (string, error) {
	a := t.Format("YYYY-MM-DD") // want "`YYYY` in the layout `YYYY-MM-DD` is not a placeholder of `time`"
	b := t.Format("2006-01-02 15:01") // want "`01` after the hour in the layout `2006-01-02 15:01` is the month"
	_, err := time.Parse(stamp, s) // want "`yyyy` in the layout `yyyy-MM-dd` is not a placeholder of `time`"
	c := t.Format("2006-01-02T15:04:05Z07:00")
	d := t.Format(time.RFC3339)
	e := t.Format("Mon Jan _2 03:04PM")
	return a + b + c + d + e, err
}
"#,
    );
}
