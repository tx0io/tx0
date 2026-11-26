match x:
    case 1 + 2: pass
    case 1j + 2: pass
    case -(1): pass
    case *a: pass
    case {**r, "a": 1}: pass
    case {a: 1}: pass
    case A(b=c, d): pass
    case _ as _: pass
    case a as b.c: pass
    case _.attr: pass
    case [a, b,: pass
    x = 1
    case ok: pass
match x:
pass
