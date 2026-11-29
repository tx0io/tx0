mod common;

use common::example;

#[test]
fn format_arguments() {
    example(
        "format-arguments",
        r#"package p

import (
	"errors"
	"fmt"
	"io"
	stdlog "log"
)

const header = "%s: %d"
const prefix = "id=%d "

func g(w io.Writer, name string, n int, args []any) error {
	fmt.Printf("%s has %d items\n", name, n)
	fmt.Printf("%s has %d items\n", name) // want "`fmt.Printf` format reads 2 arguments, but 1 is given"
	fmt.Printf("done\n", n) // want "reads 0 arguments, but 1 is given"
	_ = fmt.Sprintf("%d%%", n)
	_ = fmt.Sprintf("%d%% of %d", n) // want "reads 2 arguments, but 1 is given"
	_ = fmt.Sprintf("%*d|%-8.*f", 4, n, 2, 1.5)
	_ = fmt.Sprintf("%*d", n) // want "reads 2 arguments, but 1 is given"
	_ = fmt.Sprintf("%[2]d %[1]d", n)
	_ = fmt.Sprintf("%v %v", args...)
	_ = fmt.Sprintf(header, name, n)
	_ = fmt.Sprintf(header, name) // want "reads 2 arguments, but 1 is given"
	_ = fmt.Sprintf(prefix+header, 1, name, n)
	_ = fmt.Sprintf("\x25d", n)
	_ = fmt.Sprintf(`%s`) // want "reads 1 argument, but none is given"
	fmt.Fprintf(w, "%d\n", n)
	fmt.Fprintf(w, "%d %d\n", n) // want "reads 2 arguments, but 1 is given"
	stdlog.Printf("%s", name)
	stdlog.Fatalf("%s %s", name) // want "`stdlog.Fatalf` format reads 2 arguments"
	fmt.Println("%d items", n) // want "`fmt.Println` prints `%d` as it is; `fmt.Printf` would format it"
	fmt.Fprintln(w, "total: %v", n) // want "`fmt.Fprintln` prints `%v`"
	stdlog.Print("50% done", "100%")
	fmt.Println("a%2Fb", "%%d")
	fmt.Println(name, "%d")
	if n > 0 {
		return fmt.Errorf("%s: %w", name, errors.New("x"))
	}
	return fmt.Errorf("%s: %w", name) // want "reads 2 arguments, but 1 is given"
}

func shadowed(name string) {
	fmt := printer{}
	fmt.Printf("%s %s", name)
	log.Printf("%s %s", name)
}

type printer struct{}

func (printer) Printf(string, ...any) {}
"#,
    );
}
