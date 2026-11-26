package p

func (l *List[T]) Push(v T) { l.val = v }

func (p Pair[K, V]) Key() K { return p.k }

func (p Pair[_, _]) Len() int { return 2 }

// Methods may have their own type parameters.
func (r *Rand) Shuffle[T any](xs []T) {}
