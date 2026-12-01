mod common;

use common::example;

#[test]
fn duration_without_unit() {
    example(
        "duration-without-unit",
        r#"package p

import (
	"context"
	"net"
	"net/http"
	"time"
)

func f(ctx context.Context, start time.Time, d time.Duration) {
	c, cancel := context.WithTimeout(ctx, 30) // want "`WithTimeout` is given `30`, which is 30 nanoseconds"
	defer cancel()
	<-time.After(10) // want "`After` is given `10`, which is 10 nanoseconds"
	deadline := time.Now().Add(5) // want "`Add` is given `5`, which is 5 nanoseconds"
	if time.Since(start) > 5 { // want "the elapsed time is compared with `5`, which is 5 nanoseconds"
		return
	}
	client := &http.Client{Timeout: 15} // want "`Timeout` is set to `15`, which is 15 nanoseconds"
	dialer := net.Dialer{Timeout: 5 * time.Second, KeepAlive: 30} // want "`KeepAlive` is set to `30`, which is 30 nanoseconds"
	_, _, _, _ = c, deadline, client, dialer
	context.WithTimeout(ctx, 30*time.Second)
	time.After(d)
	time.After(0)
	time.After(1000)
	time.Now().Add(-1)
	start.Add(5)
	if time.Since(start) > d {
		return
	}
	_ = http.Server{ReadTimeout: time.Minute}
	_ = len("x") > 5
}
"#,
    );
}
