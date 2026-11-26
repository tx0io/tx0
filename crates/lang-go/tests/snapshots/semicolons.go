package p; import "fmt"; func f() { a := 1; b := 2; fmt.Println(a, b); }

func g() { return }

func h() {
	x := []int{
		1,
		2,
	}
	y := f(
		x,
	)
}
