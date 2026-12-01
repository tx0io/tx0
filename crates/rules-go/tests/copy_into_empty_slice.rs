mod common;

use common::example;

#[test]
fn copy_into_empty_slice() {
    example(
        "copy-into-empty-slice",
        r#"package p

func a(src []byte) []byte {
	dst := make([]byte, 0, len(src))
	copy(dst, src) // want "`dst` has length zero, so `copy` copies nothing into it"
	return dst
}

func b(src []int) []int {
	var out []int
	copy(out, src) // want "`out` has length zero, so `copy` copies nothing into it"
	return out
}

func c(src []byte) []byte {
	dst := make([]byte, len(src))
	copy(dst, src)
	return dst
}

func d(src []byte) []byte {
	dst := make([]byte, 0, len(src))
	dst = dst[:len(src)]
	copy(dst, src)
	return dst
}

func e(src []byte) []byte {
	dst := []byte{}
	if len(dst) < len(src) {
		return src
	}
	copy(dst, src)
	return dst
}

func f(src []byte, grow func(*[]byte)) []byte {
	dst := make([]byte, 0)
	grow(&dst)
	copy(dst, src)
	return dst
}
"#,
    );
}
