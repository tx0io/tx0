mod common;

use common::example;

#[test]
fn ineffective_recover() {
    example(
        "ineffective-recover",
        r#"package p

func f() {
	defer recover() // want "`defer recover()` defers `recover` itself, which then stops no panic"
	defer func() {
		func() {
			recover() // want "`recover` in a function literal that is called right away always returns nil"
		}()
	}()
	go func() {
		if r := recover(); r != nil { // want "`recover` in a goroutine's own function stops no panic of that goroutine"
			println(r)
		}
	}()
	defer func() {
		if r := recover(); r != nil {
			println(r)
		}
	}()
}

func handle() {
	if r := recover(); r != nil {
		println(r)
	}
}
"#,
    );
}
