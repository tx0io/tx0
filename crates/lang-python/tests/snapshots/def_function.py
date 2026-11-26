def simple(): pass

def full(a, b: int, /, c=1, *args: str, d, e: float = 2.0, **kwargs) -> bool:
    return True

def keyword_only(*, key): pass
def star_annotation(*args: *Ts): pass
async def fetch(url):
    return await get(url)

@decorator
@module.decorator(arg)
@(lambda f: f)
@x := wrap
def decorated(): ...

def generic[T, *Ts, **P](x: T) -> T: ...
def bounded[T: (int, str), U = list[int]](): ...
