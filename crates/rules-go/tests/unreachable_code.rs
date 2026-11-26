mod common;

use common::example;

#[test]
fn unreachable_code() {
    example(
        "unreachable-code",
        r#"package p

func h(n int) int {
	if n > 0 {
		return 1
		n++ // want "never reached"
	}
	for {
		break
		n-- // want "never reached"
		n--
	}
	switch n {
	case 1:
		panic("one")
		n = 2 // want "never reached"
	case 2:
		fallthrough
	default:
		n = 3
	}
	goto end
	n = 4 // want "never reached"
end:
	return n
}
"#,
    );
}
