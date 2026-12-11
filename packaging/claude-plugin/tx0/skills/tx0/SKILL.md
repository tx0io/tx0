---
name: tx0
description: Static analysis with tx0. Use after editing code, before finishing a task or committing, and when a hook or the user mentions tx0, a finding, or a finding id such as WQ9WMD91C. Covers checking, reading findings, fixing and suppressing them.
---

# tx0

tx0 is a static analyzer. It finds bugs and security problems, explains them and fixes
them where a fix keeps behaviour. Results are cached, so a check after an edit usually takes
milliseconds; run it as often as you like.

## When to run it

- A hook runs `tx0 hook` after each edit and reports the problems the edit introduced in
  this session. Deal with them before going on. Findings under `hints` are less certain and
  do not block.
- Before finishing a task, run `tx0 check --changed --hints --format agent`. It reports what
  your changes introduced, with the same hints as the hook. Leave no new finding without a
  fix or a reason.
- Findings that existed before your change are not yours to fix unless you are asked to.

When the tx0 MCP server is connected, its tools do the same: `check_changed`, `explain`,
`fix`, `suppress`, `rules_for`, and `check_text` for content not saved yet.

## Reading findings

```
tx0: 1 new problem (1 warning) in 1 file
api/order.go
  WQ9WMD91C 14:2 warning tx0/go:self-assignment `total` is assigned to itself
    14 | 	total = total
       | 	^^^^^
    why: an assignment of a value to itself has no effect
    fix (safe): remove the assignment
next: tx0 fix --finding ID | tx0 explain ID | tx0 suppress ID --reason TEXT
```

- Findings are grouped by file. Each starts with its id, then line:column, the level
  (`error`, `warning` or `note`), the rule and the message, a one-line reason and, where
  one is known, the fix as a diff.
- The id is the same on every machine and stays when unrelated code changes or the code
  is moved or reformatted. Commands take the full id or a unique prefix of 4 to 8 symbols;
  case does not matter.
- The same finding in several files has a longer id that includes the file, and that id
  changes when the file is renamed. An id that names several findings is refused with a
  list of them and their files; take the longer id of the one you mean.

## Fixing

- `tx0 fix --finding ID` applies the fix of one finding. A fix marked `unsafe` may change
  behaviour: read its diff, then apply it with `--unsafe` (MCP: `unsafe: true`). Only rules
  of tier `default` have safe fixes.
- `tx0 explain ID` shows the finding, why it matters and the corrected code.
  `tx0 explain RULE` describes a rule, such as `tx0 explain tx0/go:self-assignment`.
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
| `tx0 check --changed --hints --format agent` | what the uncommitted changes introduced |
| `tx0 check --since main --format agent` | findings new since a revision |
| `tx0 check PATH --format agent` | all findings in some files or directories |
| `tx0 explain ID` or `tx0 explain RULE` | what a finding or rule means, and the fix |
| `tx0 fix --finding ID` | apply the fix of one finding |
| `tx0 suppress ID --reason TEXT` | suppress one finding, with a reason |
| `tx0 rules --path FILE` | the rules that run on a file |

Exit codes: 0 passed, 1 findings fail the gate, 2 usage or configuration error, 3 tx0
could not run. The optional `tx0.toml` at the root sets the tier, excluded paths, rule
levels and the gate.
