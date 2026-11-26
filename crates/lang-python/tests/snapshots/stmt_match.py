match command.split():
    case [action]:
        pass
    case [action, obj]:
        pass
    case ["go", direction] | ["move", direction]:
        pass
    case [first, *rest]:
        pass
    case (a, b, *_):
        pass
    case ():
        pass
    case Point(x=0, y=0):
        pass
    case Point(x, y=1) as p if x > 0:
        pass
    case mod.Class():
        pass
    case {"key": value, 1: _, **rest}:
        pass
    case {Color.RED: 1}:
        pass
    case -1 | 1.5 | 2j | -1 + 2j | 3 - 4j:
        pass
    case "text" "joined" | b"bytes" | f"formatted":
        pass
    case None | True | False:
        pass
    case Color.RED:
        pass
    case (inner):
        pass
    case [*_]:
        pass
    case _:
        pass

match x, y:
    case 1, *others:
        pass
match *items, last:
    case _: pass
match -x:
    case _: pass
