mod common;

use common::example;

#[test]
fn return_nil_error() {
    example(
        "return-nil-error",
        r#"package p

func load(name string) (*int, error) { return nil, nil }

func f(name string) (*int, error) {
	v, err := load(name)
	if err == nil {
		return nil, err // want "`err` is nil in this branch, so nothing and no error are returned"
	}
	if nil == err {
		return v, err
	}
	if err == nil {
		err = check(v)
		return nil, err
	}
	if err != nil {
		return nil, err
	}
	return v, nil
}

func g(name string) error {
	_, err := load(name)
	if err == nil {
		return err
	}
	return nil
}

func check(*int) error { return nil }
"#,
    );
}
