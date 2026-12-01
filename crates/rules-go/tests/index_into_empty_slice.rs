mod common;

use common::example;

#[test]
fn index_into_empty_slice() {
    example(
        "index-into-empty-slice",
        r#"package p

type user struct{ Name string }

func a(users []user) []string {
	names := make([]string, 0, len(users))
	for i, u := range users {
		names[i] = u.Name // want "`names` has length zero, so assigning an element of it panics"
	}
	return names
}

func b() []int {
	s := []int{}
	s[0] = 1 // want "`s` has length zero, so assigning an element of it panics"
	return s
}

func c(users []user) []string {
	names := make([]string, len(users))
	for i, u := range users {
		names[i] = u.Name
	}
	return names
}

func d(users []user) []string {
	names := make([]string, 0, len(users))
	for _, u := range users {
		names = append(names, u.Name)
	}
	names[0] = "first"
	return names
}

func e() map[string]int {
	m := make(map[string]int, 0)
	m["a"] = 1
	return m
}

func f() []int {
	var s []int
	for i := range s {
		s[i] = 0
	}
	return s
}
"#,
    );
}
