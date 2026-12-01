mod common;

use common::example;

#[test]
fn echo_debug_mode() {
    example(
        "echo-debug-mode",
        r#"package p

import (
	"github.com/labstack/echo/v4"
)

type config struct{ Debug bool }

func serve(dev bool) {
	e := echo.New()
	e.Debug = true // want "the echo server runs in debug mode"
	e.Debug = false
	e.Debug = dev
	var c config
	c.Debug = true
	e.Logger.Fatal(e.Start(":8080"))
}
"#,
    );
}
