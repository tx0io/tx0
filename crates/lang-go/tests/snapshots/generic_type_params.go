package p

type List[T any] struct {
	next *List[T]
	val  T
}

type Pair[K comparable, V any] struct{ k K; v V }

type Tree[K, V any, C interface{ Less(K) bool }] struct{}

type Num[T ~int | ~float64] []T

type Ptr[P *C,] struct{}

type Opt[P *[]int] struct{}

type Fn[F func(int) bool] struct{}
