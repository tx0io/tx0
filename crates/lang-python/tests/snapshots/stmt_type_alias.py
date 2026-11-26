type Point = tuple[float, float]
type ListOrSet[T] = list[T] | set[T]
type Bounded[T: int, *Ts, **P] = Callable[P, T]
type WithDefault[T = int] = T
type = 1
type(x)
type.attr = 2
