mod common;

use common::example;

#[test]
fn exit_skips_defer() {
    example(
        "exit-skips-defer",
        r#"package p

import (
	"log"
	"os"
)

func run(path string) {
	f, err := os.Create(path)
	if err != nil {
		log.Fatal(err)
	}
	defer f.Close()
	if _, err := f.WriteString("x"); err != nil {
		log.Fatalf("write: %v", err) // want "`log.Fatalf` ends the program without running the deferred calls"
	}
	go func() {
		os.Exit(2)
	}()
}

func main() {
	if len(os.Args) < 2 {
		os.Exit(2)
	}
	run(os.Args[1])
}
"#,
    );
}
