# Coverage

`tx0 coverage` reads the line coverage that test tools write and maps it to the files of
the tree. tx0 does not run tests; it reads their reports.

```
$ tx0 coverage --since origin/main
line coverage: 81.4% (2310 of 2838 lines) in 96 files
new code since origin/main: 50% (1 of 2 lines)
  src/main.go: 50% (1 of 2 lines) covered; not run: 11

files with the most lines not run:
      84 not run   61.2%  src/server/handler.go
      ...

reports: coverage/lcov.info (lcov)
```

| Option | Meaning |
|---|---|
| `--coverage FILE` | a report; may be repeated. By default, the reports listed in `tx0.toml` |
| `--changed` | also the coverage of the lines changed and not yet committed |
| `--since REV` | also the coverage of the lines changed since the git revision REV |
| `--format json` | the totals, every file, new code with the lines not run, and the reports |
| `--top N` | list the N files with the most lines not run (default 10) |

The tool server offers the same report as the tool `coverage`, with the arguments
`reports`, `changed`, `since` and `top`.

## Formats

The format of a report is recognized by its content:

| Format | What is read |
|---|---|
| lcov tracefile | `SF:` and `DA:` lines |
| Cobertura XML | `line` elements of each `class`, and the `source` directories |
| JaCoCo XML | `line` elements of each `sourcefile` in its `package` |

A line is coverable when a report lists it and covered when it ran at least once; for
JaCoCo, when one of its instructions ran. Several reports are merged. Branch coverage is
not read.

## Paths

Reports name files in their own way: absolute paths from the machine that ran the tests,
paths relative to a source directory, or package directories. A path is matched to a file
of the tree as it is, relative to a Cobertura source directory, relative to the root when
it is absolute below it, and otherwise by its longest ending that names exactly one file
of the tree, so `/ci/build/repo/src/a.go` and `com/acme/Shop.java` find `src/a.go` and
`core/src/main/java/com/acme/Shop.java`. Paths that match no file, or several, are listed
in a note.

## Configuration

```toml
[coverage]
reports = ["coverage/lcov.info", "build/reports/jacoco/test/jacocoTestReport.xml"]
```

## New code

The lines changed since a revision come from `git diff` against it, and untracked files
that are not ignored count as new throughout. Coverage of new code counts the coverable
lines among them. The [quality gate](gate.md) can require a minimum for it.
