mod common;

use common::example;

#[test]
fn unread_error() {
    example(
        "unread-error",
        r#"package p

func read(path string) ([]byte, error) { return nil, nil }

func decode(data []byte) ([]byte, error) { return data, nil }

func f(path string) ([]byte, error) {
	data, err := read(path) // want "the error stored in `err` here is never read"
	data, err = decode(data)
	if err != nil {
		return nil, err
	}
	return data, nil
}

func g(path string) ([]byte, error) {
	data, err := read(path)
	if err != nil {
		return nil, err
	}
	data, err = decode(data)
	return data, err
}

func h(path string) []byte {
	data, err := read(path)
	_ = err
	return data
}
"#,
    );
}
