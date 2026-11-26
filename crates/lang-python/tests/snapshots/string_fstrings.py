f'plain'
f"{name}"
f"{a} and {b!r} and {c!s:>10} and {d!a}"
f"{value:{width}.{precision}f}"
f"{x=}" f"{x = }" f"{x=!r:^20}"
f"{{literal braces}} {x}"
f"{'quotes'} {"same quotes"} {f'{nested}'}"
f"{f"{f"{deep}"}"}"
rf"\d{n}\w" fr'{x}\n' F"{x}" RF'{x}'
f'''multi
{line
 + 1}
'''
f"{x:%H:%M}" f"{d['key']}" f"{ {'a': 1}['a'] }"
f"{(lambda: 1)()}" f"{a if b else c}" f"{x:=10}"
f"{*items,}" f"{yield}" f"{await x}"
f"\N{BULLET} {x}" f"\{x}"
f"{x # a comment
}"
f"a" "b" f"c{d}"
