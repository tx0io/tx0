with open(path) as f:
    pass
with a as x, b as (y, z), c:
    pass
with (
    open(a) as first,
    open(b) as second,
):
    pass
with (a, b):
    pass
with (a, b) as pair:
    pass
with (yield):
    pass
with (x for x in y):
    pass
with (a, *b):
    pass
with ():
    pass
async def f():
    async with lock: pass
