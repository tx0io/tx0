mod common;

use common::example;

#[test]
fn defer_before_error_check() {
    example(
        "defer-before-error-check",
        r#"package p

import (
	"database/sql"
	"net/http"
	"os"
)

func get(url string) error {
	resp, err := http.Get(url)
	defer resp.Body.Close() // want "`resp.Body.Close` is deferred before `err` is checked"
	if err != nil {
		return err
	}
	return nil
}

func query(db *sql.DB) (n int, err error) {
	rows, err := db.Query("select 1")
	defer rows.Close() // want "`rows.Close` is deferred before `err` is checked"
	if n = 1; err != nil || n == 0 {
		return 0, err
	}
	var queryErr error
	rows, queryErr = db.Query("select 2")
	defer rows.Close() // want "`rows.Close` is deferred before `queryErr` is checked"
	if nil != queryErr {
		return 0, queryErr
	}
	return n, nil
}

func checkedFirst(url string) error {
	resp, err := http.Get(url)
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	return nil
}

func zeroValueIsFine() error {
	dir, err := os.MkdirTemp("", "p")
	defer os.RemoveAll(dir)
	if err != nil {
		return err
	}
	return nil
}

func usedBeforeTheCheck(url string) error {
	resp, err := http.Get(url)
	defer resp.Body.Close()
	log(err)
	if err != nil {
		return err
	}
	return nil
}

func notChecked(url string) {
	resp, err := http.Get(url)
	defer resp.Body.Close()
	_ = err
}

func notAnError(m map[string]*os.File, name string) {
	f, ok := open(name)
	defer f.Close()
	if ok != nil {
		return
	}
}

func shadowed(url string) error {
	resp, err := http.Get(url)
	{
		resp := fallback()
		defer resp.Body.Close()
		if err != nil {
			return err
		}
	}
	_ = resp
	return nil
}

func methodResult(c *http.Client, req *http.Request) error {
	resp, err := c.Do(req)
	defer resp.Close() // want "`resp.Close` is deferred before `err` is checked"
	if err != nil {
		return err
	}
	return nil
}

func log(error)                    {}
func open(string) (*os.File, *int) { return nil, nil }
func fallback() *http.Response     { return nil }
"#,
    );
}
