# Calibration

Which rules run by default is decided on a fixed corpus of open-source projects, with the
same tool and the same policy for every language, instead of on the few trees a rule was
written against. The numbers are in [summary.md](summary.md); this page explains how they
are made and how they turn into tiers.

## Corpus

[corpus.tsv](corpus.tsv) lists 30 to 50 projects per language: popular, maintained projects
of different kinds (libraries, frameworks, web applications, command-line tools, mobile
apps, servers, databases), each pinned at a commit, with its license. The list covers the
languages tx0 has packs for and those it will have, so that a new pack is measured on
projects chosen before it existed.

```
cargo xtask calibrate fetch [--lang L]... [--jobs N] [--budget-gb N]
```

fetches each project as a tarball of its pinned commit into
`~/.cache/tx0-calib/<lang>/<name>` (or `$TX0_CALIB`), without history and without binary
files. A project that is already on the machine as a benchmark tree is linked instead,
which costs no space; its commit column is `-`. `manifest.tsv` next to the trees lists what
is there, with size and number of files. The whole corpus takes about 25 GB.

Left out of every project: directories of vendored code and build output (`vendor`,
`third_party`, `node_modules`, `dist` and similar) and minified files. Generated files that
say so are left out by the language packs. Findings in test code (test directories,
fixtures, test data and files named as tests) are counted apart and play no part in the
tiers, because code under test often does on purpose what rules look for.

## Measuring

```
cargo xtask calibrate run [--lang L]... [--binary PATH] [--jobs N] [--cost]
```

checks every project with a release build at tier `all` and keeps the findings and the
lines of code per language. A project is checked again only when the binary or the project
changed. The cache of each check is deleted after it, because the caches of the whole
corpus would take gigabytes. `--cost` also measures what each rule costs, one project at a time.

```
cargo xtask calibrate report
```

writes [summary.md](summary.md). Per rule:

| Column | Meaning |
|---|---|
| Code | findings outside test code |
| Tests | findings in test code |
| Projects | projects with findings outside test code |
| Top share | the share of the findings outside test code in the project with the most |
| Per KLOC | findings outside test code per thousand lines of code of the language |
| Fix | the share of findings that come with a fix |
| CPU | the share of the language's analysis time the rule takes on its own |
| Judged, True, False, Intended | verdicts on findings that are still reported |
| Precision | true verdicts among all verdicts |
| Lower bound | the lower bound of the one-sided 95 % Wilson interval of the precision |

## Judging findings

```
cargo xtask calibrate sample [--rule ID]... [--lang NS] [--tier T] [--candidates] [-n N] [--seed S] [--out FILE]
cargo xtask calibrate record FILE...
```

`sample` writes a sheet of random findings outside test code for each chosen rule (by
default the rules of the default tier; `--candidates` adds the recommended rules that find
bugs or security problems), up to `-n` (25) judged findings per rule. It takes one finding
per project in turn, so that one project cannot fill a sample, and skips findings that are
already judged. Next to the sheet, a text file shows the lines around each finding.

Each row gets a verdict after reading the code:

- `true`: the code has the defect or the problem the rule describes.
- `false`: the rule misread the code; the finding is wrong.
- `intended`: the code does what the rule says, on purpose, and the finding is of no use to
  its authors, such as an identical comparison that tests NaN or a deliberate endless loop.

`record` adds the judged rows to [verdicts.tsv](verdicts.tsv): rule, verdict, project,
path, line, the finding's identity and an optional note. The identity stays the same when
unrelated code changes, so verdicts carry over to later runs and accumulate. A verdict
whose finding is no longer reported, because the rule was narrowed or the code changed, no
longer counts.

A verdict counts for every finding outside test code with its rule, project and identity,
so copies of one file in a project are judged together.

Precision counts `intended` against the rule: for the project it is noise all the same.
`false` and `intended` are kept apart because they ask for different changes: a false
finding is a defect of the rule, an intended one may call for a narrower rule or a lower
tier.

## Policy

The proposed tier in the summary follows these rules, in this order:

0. **All**: rules that are already outside the tiers stay there, and so does any rule with
   more than 20,000 findings outside test code on the corpus of its language. At that
   volume the findings are noise to most projects and cost time, whatever their precision.
1. **Strict**: rules about style, naming, layout, metrics with thresholds and opinion. They
   are right for some projects and noise for others, whatever their precision.
2. **Default**: rules about a bug, a security problem or a clear misuse of an API (tags
   `bug` or `security`) whose precision has a lower bound of at least 90 %, or whose
   findings outside test code were all judged and all true. A rule whose findings outside
   test code mostly come from one project (five or more findings, and one project with
   more than 60 % of them) is held back in recommended, because its precision then says
   more about that project than about the rule.
3. **Recommended**: rules with a precision of at least 75 %, and rules about smells and
   performance that are worth fixing but are not defects.
4. **Strict**: everything else.

A rule needs at least 20 judged findings, or all of them when it has fewer, before it moves.
A rule with no findings outside test code in the whole corpus keeps its tier: there is
nothing to measure, and a precise rule that rarely fires costs nothing by default. With 20
judged findings, all true, the lower bound is 88 %; 25 are needed for 90 %. Rules with
fewer findings in the corpus are judged completely, which gives their precision on the
corpus exactly.

Rules for a framework or a test library run only on files that import it: they check for
the import themselves, so having them in a tier costs nothing in projects that do not use
the framework.

## Validation

```
cargo xtask calibrate --validate [--count N] [--binary PATH] [--timeout SECONDS]
```

measures what a user of tx0 sees on 100 projects of the corpus, as the basis of public
claims about speed, memory, robustness and findings. The projects are chosen from
`corpus.tsv` alone: as many from each language as the count allows, spread evenly over the
sizes of that language's projects; `manifest.tsv` marks them in a ninth column. For each
project it records the files and lines, a cold check at tier `default` with an empty cache
and a warm one with that cache (wall time, CPU time and peak memory), every panic, crash,
error exit or timeout, the findings outside test code per thousand lines, how many of them
have a true verdict, and the time `tx0 hook` takes after one source file was edited. The
machine, the binary, the commit and the load on the machine are recorded with the numbers.

[validation.md](validation.md) shows the results, with the median, the 90th percentile and
the worst project per measure, for all projects and per language;
[validation.json](validation.json) holds the same for programs such as the website. A
project's results are reused while neither the binary nor the project changed.

## Certainty

```
cargo xtask calibrate certainty [--check]
```

writes [certainty.rs](certainty.rs) from the verdicts: per rule, the findings judged true
and those judged false or intended. The certainty of a rule's findings is computed from
this table once a rule has enough verdicts; rerun the command after `record`.

## Rerunning

The corpus is meant to be rerun whenever a language pack lands or rules change:

```
cargo xtask calibrate fetch
cargo xtask calibrate run --cost
cargo xtask calibrate sample --candidates --out sheet.tsv   # judge the new rows
cargo xtask calibrate record sheet.tsv
cargo xtask calibrate certainty
cargo xtask calibrate report
```

Tier changes that follow from the summary are made in the rules themselves, one commit per
language, with the numbers in the commit message.
