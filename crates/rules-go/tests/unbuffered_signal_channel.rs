mod common;

use common::example;

#[test]
fn unbuffered_signal_channel() {
    example(
        "unbuffered-signal-channel",
        r#"package p

import (
	"os"
	"os/signal"
)

func f() {
	stop := make(chan os.Signal)
	signal.Notify(stop, os.Interrupt) // want "`stop` has no buffer, so a signal that arrives while nobody receives is lost"
	<-stop
	ok := make(chan os.Signal, 1)
	signal.Notify(ok, os.Interrupt)
	<-ok
}
"#,
    );
}
