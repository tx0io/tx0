mod common;

use common::example;

#[test]
fn reflect_value_equality() {
    example(
        "reflect-value-equality",
        r#"package p

import "reflect"

func f(a, b any, v reflect.Value) bool {
	if reflect.ValueOf(a) == reflect.ValueOf(b) { // want "`==` on `reflect.Value`s compares their internals, not the values they hold"
		return true
	}
	if v != reflect.ValueOf(b) { // want "`!=` on `reflect.Value`s compares their internals, not the values they hold"
		return true
	}
	return reflect.ValueOf(a).Equal(reflect.ValueOf(b)) || reflect.TypeOf(a) == reflect.TypeOf(b)
}
"#,
    );
}
