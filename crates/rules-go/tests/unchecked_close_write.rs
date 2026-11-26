mod common;

use common::example;

#[test]
fn written_files() {
    example(
        "unchecked-close-write",
        r#"package p

import (
	"encoding/json"
	"fmt"
	"os"
)

func save(path string, v any) error {
	f, err := os.Create(path)
	if err != nil {
		return err
	}
	defer f.Close() // want "the error of `f.Close` is lost"
	return json.NewEncoder(f).Encode(v)
}

func appendLine(path, line string) error {
	f, err := os.OpenFile(path, os.O_APPEND|os.O_CREATE|os.O_WRONLY, 0o644)
	if err != nil {
		return err
	}
	defer f.Close() // want "the error of `f.Close` is lost"
	_, err = fmt.Fprintln(f, line)
	return err
}

func patch(path string, at int64) error {
	f, err := os.OpenFile(path, os.O_RDWR, 0)
	if err != nil {
		return err
	}
	defer f.Close() // want "the error of `f.Close` is lost"
	_, err = f.WriteAt([]byte{0}, at)
	return err
}

func inspect(path string) (int64, error) {
	f, err := os.OpenFile(path, os.O_RDWR, 0)
	if err != nil {
		return 0, err
	}
	defer f.Close()
	info, err := f.Stat()
	if err != nil {
		return 0, err
	}
	return info.Size(), decode(f)
}

func decode(*os.File) error { return nil }
"#,
    );
}

#[test]
fn files_whose_close_is_checked_or_not_written() {
    example(
        "unchecked-close-write",
        r#"package p

import "os"

func read(path string) error {
	f, err := os.Open(path)
	if err != nil {
		return err
	}
	defer f.Close()
	return decode(f)
}

func checked(path string, data []byte) error {
	f, err := os.Create(path)
	if err != nil {
		return err
	}
	defer f.Close()
	if _, err := f.Write(data); err != nil {
		return err
	}
	return f.Close()
}

func synced(path string, data []byte) error {
	f, err := os.Create(path)
	if err != nil {
		return err
	}
	defer f.Close()
	if _, err := f.Write(data); err != nil {
		return err
	}
	return f.Sync()
}

func touch(path string) error {
	f, err := os.Create(path)
	if err != nil {
		return err
	}
	defer f.Close()
	return nil
}

func elsewhere(path string) func() {
	f, _ := os.Create(path)
	return func() {
		defer f.Close()
		f.WriteString("x")
	}
}

func flags(path string, mode int) error {
	f, err := os.OpenFile(path, mode, 0)
	if err != nil {
		return err
	}
	defer f.Close()
	_, err = f.WriteString("x")
	return err
}

func decode(*os.File) error { return nil }
"#,
    );
}
