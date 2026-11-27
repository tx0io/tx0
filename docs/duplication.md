# Duplicated code

tx0 finds runs of code that occur more than once in a tree, across files and within one
file. `tx0 metrics` reports how much of the code is duplicated and lists the longest runs:

```
duplicated: 46 of 1210 lines of code (3.8%) in 2 runs of at least 100 tokens
    164 tokens  api/orders.go:40-61  repeats  api/invoices.go:52-73
    120 tokens  web/list.ts:12-30  repeats  web/table.ts:8-26
```

With `--format json`, the report has a `duplication` object with the totals, every run
with both of its places, and the number of duplicated lines of each file.

## What counts

Code is compared as tokens: whitespace, line breaks and comments do not matter, and every
literal, such as a number or a string, counts as equal to every other literal of its kind.
Names of variables, functions and types have to be equal. Imports, package clauses and
`#include` lines are left out. A run counts when it has at least `min_tokens` tokens and
spans at least `min_lines` lines. Of the two places of a run, the one that comes first in
the order of paths and lines is the original and the other the copy; a run that occurs
three times is reported as two copies, each of the occurrence before it.

A line is duplicated when a token of a run starts on it. The share of duplicated code is
the number of duplicated lines over the lines of code of the files searched.

## Configuration

```toml
[duplicates]
min_tokens = 100          # the fewest tokens of a run (at least 10)
min_lines = 5             # the fewest lines it spans
exclude = ["**/*_test.go", "testdata/**"]
level = "warning"         # of duplicate-code findings: note, warning, error or off
```

Every key is optional. Generated files and files matched by `exclude` at the top level
are never searched.

## Findings

With a `[duplicates]` table in `tx0.toml`, `tx0 check` also reports every copy as a
finding of the rule `tx0/core:duplicate-code`, on the first line of the copy:

```
warning[tx0/core:duplicate-code]: lines 40-61 repeat lines 52-73 in api/invoices.go
  --> api/orders.go:40:1  6f0e2a9c
```

The whole tree is searched even when `tx0 check` is limited to some paths, so a copy in
those paths of code elsewhere is found. With `--changed` and `--since`, a copy counts as
new when its file changed. Without the table, duplicated code is measured but not
reported as findings, since the search reads the whole tree.

## How it works

The token stream of each file is cached with its other measures. From it, tx0 keeps a few
fingerprints per file: hashes of short runs of tokens, of which only the smallest in each
window of positions is kept, so that two equal runs of `min_tokens` tokens always share
one. Fingerprints are cached by the content of the file and `min_tokens`. Positions with
equal fingerprints are then compared token by token and extended as far as the tokens
agree, which reads the token streams of only those files. After an edit, only the edited
files are fingerprinted again.
