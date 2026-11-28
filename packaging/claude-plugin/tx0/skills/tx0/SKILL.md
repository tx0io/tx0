---
name: tx0
description: Static analysis with tx0 for Go, Python, JavaScript, TypeScript, Java and C. Use after editing code in those languages, before finishing a task or committing, and when a hook or the user mentions tx0, a finding, or a finding id such as WQ9WMD91C. Covers checking, reading findings, fixing and suppressing them.
---

# tx0

tx0 is a static analyzer. It finds bugs and security problems, explains them and fixes
them where a fix keeps behaviour. Results are cached, so a check after an edit usually takes
milliseconds; run it as often as you like.

## When to run it

- After changing code, run `tx0 check --changed --format agent`. It reports only the
  findings that are new in the uncommitted changes.
- Before finishing a task, run it again. Leave no new finding without a fix or a reason.
- A hook may report "tx0 found new problems in the edited files" after an edit. Those
  findings come from that edit; deal with them before going on.
- Findings that existed before your change are not yours to fix unless you are asked to.

When the tx0 MCP server is connected, its tools do the same: `check` (with
`changed: true`), `check_text` for content not saved yet, `fix`, `explain` and `suppress`.

## Reading findings

```
tx0: 1 finding (1 warning) in 1 file; gate failed: findings 1 > 0
api/order.go
  WQ9WMD91C 14:2 warning tx0/go:self-assignment `total` is assigned to itself
    14 | 	total = total
       | 	^^^^^
    note: an assignment of a value to itself has no effect
next: tx0 explain ID | tx0 suppress ID --reason TEXT
```

- The first line counts the findings and gives the result of the gate.
- Findings are grouped by file. Each starts with its id, then line:column, the level
  (`error`, `warning` or `note`), the rule and the message. A fix, where one is known,
  follows as a diff.
- The id is the same on every machine and stays when unrelated code changes or the code
  is moved or reformatted. Commands take the full id or a unique prefix of 4 to 8 symbols;
  case does not matter.

## Fixing

- `tx0 fix --finding ID` applies the fix of one finding.
- `tx0 fix --dry-run --diff` shows every fix that keeps behaviour as a diff; `tx0 fix`
  applies them.
- `tx0 explain ID` shows the finding, why it matters and its fix. `tx0 explain RULE`
  describes a rule, such as `tx0 explain tx0/go:self-assignment`.
- Without a fix, change the code yourself and check again.

## Suppressing

If a finding is wrong, or the code is meant to be that way:

```
tx0 suppress ID --reason "why this is fine"
```

This writes the suppression comment in the syntax of the file and checks that it
suppresses only that finding. Do not write suppression comments by hand, and do not
suppress a finding only to make the check pass; tell the user instead.

## Commands

| Command | Does |
|---|---|
| `tx0 check --changed --format agent` | findings new in the uncommitted changes |
| `tx0 check --since main --format agent` | findings new since a revision |
| `tx0 check PATH --format agent` | all findings in some files or directories |
| `tx0 explain ID` or `tx0 explain RULE` | what a finding or rule means, and the fix |
| `tx0 fix --finding ID` | apply the fix of one finding |
| `tx0 suppress ID --reason TEXT` | suppress one finding, with a reason |
| `tx0 rules --path FILE` | the rules, and whether each runs on a file |

Exit codes: 0 passed, 1 findings fail the gate, 2 usage or configuration error, 3 tx0
could not run. The optional `tx0.toml` at the root sets the tier, excluded paths, rule
levels and the gate.
