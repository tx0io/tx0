def f(a=1, b): pass
def f(*, **k): pass
def f(*): pass
def f(**k, a): pass
def f(/): pass
def f(a, /, /): pass
def f(*a, *b): pass
def f(*, a, /): pass
def f(*a=1): pass
def f(**k=1): pass
lambda a=1, b: 0
def f[*Ts: int](): pass
def f[](): pass
class C[T = *Ts]: pass
def f(1): pass
