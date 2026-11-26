package p

func none()

func unnamed(int, string, []byte) (int, error)

func grouped(a, b int, c string) (n int, err error)

func variadic(format string, args ...any)

func unnamedVariadic(...int)

func types(f func(int) int, ch <-chan int, m map[string][]int) func() error

func trailing(
	a int,
	b string,
) {
}
