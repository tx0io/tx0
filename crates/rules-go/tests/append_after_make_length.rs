mod common;

use common::example;

#[test]
fn append_after_make_length() {
    example(
        "append-after-make-length",
        r#"package p

type user struct{ Name string }

func names(users []user) []string {
	out := make([]string, len(users))
	for _, u := range users {
		out = append(out, u.Name) // want "`out` was made with a length, so this appends after that many zero values"
	}
	return out
}

func indexed(users []user) []string {
	out := make([]string, len(users))
	for i, u := range users {
		out[i] = u.Name
	}
	return append(out, "extra")
}

func capacity(users []user) []string {
	out := make([]string, 0, len(users))
	for _, u := range users {
		out = append(out, u.Name)
	}
	return out
}
"#,
    );
}
