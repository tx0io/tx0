# Metrics

`tx0 metrics` measures the files of a tree and their functions, and reports
[duplicated code](duplication.md):

```
$ tx0 metrics
2 files, 17 lines, 14 lines of code, 1 comment lines (7.14% of code)
3 functions; complexity 8 in total, 2.6 per function, at most 5; nesting at most 7
longest function 10 lines of code; most parameters 2

functions by complexity:
  complexity  nesting  length  params  function
           5        7      10       2  src/main.go:4 F
           2        1       2       1  lib/h.py:1 h
           1        0       1       0  src/main.go:15 G

2 files measured, 0 from the cache
```

| Option | Meaning |
|---|---|
| `PATH...` | measure only these files and directories |
| `--format json` | every file and function, the totals and the ranked functions as one JSON object |
| `--top N` | rank N functions (default 10, 0 for none) |
| `--sort S` | rank by `complexity` (default), `nesting`, `length` or `params` |
| `--files` | also list every file with its totals |
| `--root DIR` | the root of the tree, as for `tx0 check` |

The tool server offers the same report as the tool `metrics`, with the arguments `paths`,
`top`, `sort` and `max_files`. Its structured result lists only the `top` functions and the
`top` longest duplicated runs, and with `paths` at most `max_files` files (default 50) with
their totals and the count of their functions; each list says how many it left out.
`comment_density` and the duplication `density` are percents of lines of code: 3.27 means
3.27 comment lines per 100 lines of code.

## What is measured

| Measure | Definition |
|---|---|
| lines | lines of the file |
| code | lines with at least one token |
| comments | lines with at least part of a comment; a line can count as code and as comment |
| complexity | one plus the decision points of a function |
| nesting | the decision points of a function, each weighted by its depth |
| length | lines of code of a function |
| params | parameters a function declares, as written |

**Decision points** are branches (`if`, `elif`, `else if`), loops (including the loops
of comprehensions), each `case` other than `default`, exception handlers, conditional
expressions and the short circuit operators `&&`, `||`, `and`, `or` and `??`. Complexity
is the number of paths through a function, counted on its syntax.

**Nesting** is tx0's own measure of how hard a function is to follow. Each decision point
counts one plus the number of branches, loops, cases, handlers, conditional expressions
and nested anonymous functions that enclose it within the function. An `else if` weighs
as much as the `if` it continues, and a short circuit operator counts one wherever it is.
A function with the same decisions one after another scores close to its complexity; one
that hides decisions inside decisions scores far above it. For example:

```go
func F(a, b int) int {
	if a > 0 && b > 0 {         // if: 1, &&: 1
		for i := 0; i < a; i++ { // 2
			if i == b {          // 3
				return i
			}
		}
	}
	return 0
}
```

has complexity 5 and nesting 7.

A **function** is a named function, method or constructor, or an anonymous function at
the top level or bound to a name, such as `const f = () => ...`. Other anonymous functions,
such as callbacks and lambdas, count toward the function they are written in, one level
deeper. The totals of a file are the sums over its functions and the decisions outside
them.

Files that no language pack handles, files matched by `exclude` in `tx0.toml` and files
that say they were generated are not measured.

## Caching

Measures depend only on the content of a file and the parser of its language. `tx0 check`
takes them in the same pass that runs the rules, from the same syntax tree, and stores
them in the cache beside the analysis; `tx0 metrics` takes them for files it finds no
measures for. A second report on an unchanged tree reads only the cache. The metrics and
the token stream used to find [duplicated code](duplication.md) are separate entries, so a report
of metrics reads only the small one.
