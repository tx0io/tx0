# Quality gate

`tx0 gate` decides whether a change is good enough to merge. It checks the tree, measures
it, searches it for duplicated code, reads coverage reports, and compares the results with
the conditions in `tx0.toml`. It exits with 0 when every condition holds and with 1 when
one fails, so it can stop a CI job:

```
$ tx0 gate --since origin/main
new code since origin/main: 9 lines in 1 files
  ok    new errors 0 <= 0
  FAIL  new warnings 1 > 0
  ok    new duplication 0% <= 5%  (0 of 8 new lines of code)
  FAIL  new complexity 4 > 3  (highest of 1 functions)
          main.go:10 G has complexity 4
  FAIL  new coverage 33.33% < 80%  (1 of 3 coverable lines)
          main.go: lines 12, 14 not covered
overall:
  ok    overall duplication 0% <= 10%  (0 of 15 lines of code)
  ok    overall complexity 4 <= 10  (highest of 2 functions)
  ok    overall coverage 57.14% >= 50.5%  (4 of 7 coverable lines)
gate failed: 3 of 8 conditions
```

| Option | Meaning |
|---|---|
| `--since REV` | new code is what changed since the git revision REV |
| `--changed` | new code is what changed and is not yet committed |
| `--coverage FILE` | a coverage report; may be repeated. By default, those under `[coverage]` |
| `--format agent` | one line with the verdict and the failed conditions, then what makes each fail |
| `--format json` | every condition with its scope, actual value, limit and what makes it fail |
| `--root DIR` | the root of the tree, as for `tx0 check` |

The tool server offers the gate as the tool `gate`, with the arguments `changed`, `since`
and `reports`; it answers in the agent format and with the JSON as structured content.
A failing condition on findings lists up to 10 of them with place, rule, message and id, and
says what it counted. The tool also says how its counts relate to those of `check_changed`,
which counts from the start of its session.

## Conditions

```toml
[gate]                  # what tx0 check and tx0 gate report: new findings with
errors = 0              # --since or --changed, all findings without
warnings = 20

[gate.new]              # the lines changed since the revision
errors = 0
warnings = 0
duplication = 3         # percent of the new lines of code, at most
complexity = 15         # of each function that a new line touches, at most
coverage = 80           # percent of the coverable new lines, at least

[gate.overall]          # the whole tree
duplication = 5
complexity = 40
coverage = 60.5
```

Every condition is optional, and percentages may have decimals. `errors`, `warnings`,
`notes` and `findings` count findings by level and in total. Conditions on new code need
`--since` or `--changed`; without either, they are left out and the report says so.

- **Findings** on new code are the ones `tx0 check --since` reports: compared by rule and
  identity, so moved or reformatted code does not count as new.
- **Duplication** on new code is the share of new lines of code that are part of a
  duplicated run, anywhere in the tree. See [duplication](duplication.md).
- **Complexity** is the [complexity](metrics.md) of the most complex function; on new
  code, of the most complex function that a changed line touches. A failed condition lists
  the functions over the limit.
- **Coverage** is the share of coverable lines that ran, read from the reports described in
  [coverage](coverage.md). On new code it counts the coverable lines among the changed
  ones and lists those that did not run; with no coverable new lines it holds. Overall,
  a missing report fails the condition.

Without a `[gate]` table, the gate fails on any finding, as `tx0 check` does.

## In CI

Fetch the branch to compare with, then run the gate on the merge base:

```
git fetch origin main
tx0 gate --since origin/main --coverage coverage/lcov.info
```

New lines come from `git diff` against the revision, and untracked files count as new
throughout. The cache makes a second run on the same tree cost little, so the gate can
also run in the hooks of coding agents.
