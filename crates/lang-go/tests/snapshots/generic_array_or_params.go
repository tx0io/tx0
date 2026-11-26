package p

// These brackets hold array lengths, not type parameters.
type A [N]int

type B [N * M]byte

type C [P * C]int

type D [len(x)]int

type E [pkg.Size]int

type F [f(chan int)()]int

// These hold type parameters.
type G[P (C),] int

type H[T *net.IPNet | string, V any] struct{}
