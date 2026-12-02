# Choosing rules

`tx0.toml` chooses which rules run in three ways that combine: a tier for everything,
packs for topics, and depth for how far rules may look. Presets add the rules of a
published list of weaknesses, and a profile is a named choice of tier, packs and depth for
one use. Without any of them, tx0 runs the rules of the tier `default`.

## Tier

```toml
tier = "recommended"
```

`default` holds bugs and security problems with measured precision. `recommended`,
`strict` and `all` each add rules, and each includes the ones before it. A file with only
`tier` means what it always meant; packs and depth change nothing until they are written.

## Presets

A preset turns on the rules of a published list of weaknesses, whatever their tier. It is a
list of names at the top of `tx0.toml`, before the first table such as `[packs]`:

```toml
tier = "default"
presets = ["owasp-top-10", "cwe-top-25"]
```

| Preset | Turns on the rules tagged with a weakness of |
|---|---|
| `owasp-top-10` | the OWASP Top 10 (2021), by its CWE numbers or an `owasp-` tag |
| `cwe-top-25` | the CWE Top 25 Most Dangerous Software Weaknesses (2024) |

A preset only adds to the rules the tier chose. An entry of `[packs]` that names a rule's
pack decides again, and depth still applies: under the profile `agent`, which runs nothing
deeper than `project`, the deep rules of a preset stay off.

```toml
presets = ["owasp-top-10"]

[packs]
"security/crypto" = "default"   # of this pack only the rules of the tier default, preset or not
```

`tx0 packs` lists the presets with how many rules each turns on and how many of them run,
`tx0 rules --preset owasp-top-10` lists those rules, and `tx0 explain RULE FILE` says when a
preset turned a rule on. An unknown name is an error that suggests the closest one.

## Packs

Every rule is in exactly one pack, an analysis topic that means the same in every
language: `security/injection` holds the injection rules of Go, Java, Python and the
others alike. Packs are grouped into themes: `security`, `reliability`, `performance`,
`maintainability`, `style`, `accessibility` and `frameworks`. `tx0 packs` lists them with
their rules by language, tier and depth, and `docs/packs.md` has the same table.

`[packs]` gives a pack, a theme or `*` its own tier, or turns it off:

```toml
tier = "recommended"          # for everything else

[packs]
security = "all"              # every pack of the theme, the same as "security/*"
style = "off"
"reliability/null-safety" = "strict"
```

A pack wins over its theme, and a theme over `*`. Where no entry names a pack, the tier
decides.

## Depth

Each rule has a depth:

| Depth | The rule reads |
|---|---|
| `fast` | one file, including the flow of values within its functions |
| `project` | the declarations of the whole project: types, imports and members across files |
| `deep` | values followed across functions and files, such as input that reaches a query |

Depth is a limit. `default` in `[depth]` sets the deepest rules that run; a pack entry
written as a table sets its own:

```toml
[packs]
"security/injection" = { tier = "all", depth = "deep" }
"reliability/null-safety" = { tier = "recommended", depth = "project" }
"style/*" = "off"

[depth]
default = "project"           # nothing deeper, unless a pack says
```

`[depth]` also takes a tier for the rules of one depth: `deep = "default"` runs deep rules
of the tier `default` only, and `deep = "off"` none of them.

## Profiles

```toml
profile = "ci"
```

| Profile | What it chooses |
|---|---|
| `agent` | every pack, and nothing deeper than `project`, so a check after an edit stays short in projects that run deep rules |
| `none` | no profile, the same as leaving `profile` out |
| `ci` | the tier `recommended` when `tx0.toml` sets none, at every depth |
| `audit` | what `ci` chooses, and every security rule at every depth |

In this order each profile runs at least the rules of the one before it, for the same
`tx0.toml`. Entries of `tx0.toml` win over those of the profile, so a profile can be
adjusted line by line.

The ids of findings from a check with a profile, `--tier` or `--use` work with
`tx0 explain`, `tx0 fix` and `tx0 suppress` as well: these commands take the rule of the
last check's finding even when the configuration does not run it.

`profile` applies to every command: `tx0 check`, `tx0 hook`, the tool server (`tx0 mcp`),
the gate and `tx0 explain`. What the hook reports while an agent edits is then what
`tx0 check --changed` and the tool `check_changed` report at the end. The tier `default`
has no deep rules, so `agent` changes nothing there.

To check differently in the hook alone, `[hook]` names its profile:

```toml
tier = "recommended"

[hook]
profile = "agent"   # the hook leaves out deep rules; tx0 check runs them
```

`profile` in `[hook]` takes the same names, `none` included, and replaces `profile` for the
hook. The hook then reports less than a check at the end, and `tx0 explain RULE FILE` says
for each rule whether the hook runs it. A suppression of a rule that a check does not run,
for its profile, tier, packs or the path, is not reported as matching no finding.

### Security hints in the checks of an agent

When an agent checks its own changes (`tx0 hook` and the tool `check_changed`), and with
`tx0 check --hints`, tx0 also runs every security pack except
`security/open-redirect` at the tier `recommended`. This includes the rules that follow input
to a sink within the checked files, and a few rules of the tier `strict` whose findings are
narrow: a NoSQL filter or a whole model taken from the request body, a JSON Web Token
decoded without a check or with the algorithm `none`, an expiry check turned off, a redirect
to an address read from the page's URL, use after free, double free and a loop past the end
of an array in C, among others. Their certainty is medium, so they come as hints and do
not block. Only findings the change introduced are shown. `tx0 check` without `--hints`
does not run them, in any format, and neither do the gate and CI checks.

They are added only where they add rules: when `tx0.toml` sets no profile, `[hook]` names
none, the tier is `default`, and the command line has no `--profile`, `--tier` or `--use`.
Entries of `[packs]` win over them, and a line of `[rules]` over one of the narrow rules. To
turn them off:

```toml
[hook]
security-hints = false
```

`tx0 explain RULE FILE` names them as the reason a security rule runs in the hook.

## The command line

`--use` takes the same choices as a list, and wins over `tx0.toml`:

```
tx0 check --use security:all,style:off,deep:off
tx0 check --use security/injection:all:deep,reliability/*:recommended:project
tx0 check --use depth:fast
tx0 check --profile audit
tx0 hook --profile agent
```

An item is `PACKS:TIER`, `PACKS:TIER:DEPTH` or `PACKS:DEPTH` for packs, `DEPTH:TIER` for the
rules of a depth, and `depth:DEPTH` for the deepest rules that run. `tx0 rules --pack
security/injection` and `tx0 rules --depth deep` list the rules of a pack or a depth.

## Which line decided

From weakest to strongest: the tier, presets, the profile, `[packs]` and `[depth]`,
`--use`, `[rules]`, `[[overrides]]`. A rule id in `[rules]` turns a rule on whatever the
packs and depth say. `tx0 explain RULE FILE` names each step:

```
tx0/go:sql-query-from-request on main.go: off
  the rule is in tier `recommended`, the project uses `recommended` (at line 1 of tx0.toml)
  the rule is in pack `security/injection`; `security/*` = "all" (tx0.toml:4) includes tier `recommended`
  the rule is deep; the deepest that run is project, from the default in [depth] (tx0.toml:7), so it does not run
```

`tx0 ui` shows the same in its settings, under Packs, where the tier and depth of each pack
can be changed.

## Update check

```toml
update_check = false
```

Checks never leave your machine. Commands you run in a terminal (`tx0 check`, `tx0 fix`,
`tx0 status`, `tx0 tree`, `tx0 metrics`, `tx0 ui` and `tx0 watch`) look for a new version
of tx0 once a day: a plain HTTPS request for `https://tx0.io/latest.json` with the
user agent `tx0/<version>`, on a thread of its own with a timeout of two seconds, never
waited for. The answer is kept in the cache directory, and when it names a newer
release, the command ends with one line on standard error that says how to update.

Nothing is fetched when standard output or standard error is not a terminal, with
`--format json`, `sarif` or `agent`, with `--quiet`, when `CI` or another variable of a
CI service is set, and never by `tx0 hook`, `tx0 lsp`, `tx0 mcp` or the daemon.

To turn it off, set `update_check = false` in the project's `tx0.toml`, or in
`tx0.toml` in the configuration directory of tx0 (`~/.config/tx0`, on macOS
`~/Library/Application Support/tx0`, on Windows `%APPDATA%\tx0`, or `TX0_CONFIG_DIR`)
for every project; of the settings, only `update_check` is read from there. The variables
`TX0_NO_UPDATE_CHECK=1` and `DO_NOT_TRACK=1` turn it off as well.

## Which language a file is in

The extension of a file's name says which language it is in. Headers named `.h` are
shared by C and C++: a header that holds what only C++ has, outside comments, strings and
groups such as `#ifdef __cplusplus` (a namespace, a template, a class definition, a base
class, an access specifier, a using declaration or alias, an operator function, `extern
"C"` or qualified names such as `a::b`), is checked as C++. Other headers go to the
language with more files of its own in the tree. A header with Objective-C in it
(`@interface`, `@implementation`, `@protocol`, `@end` or `#import`) is never taken for
C++; tx0 does not check Objective-C, so such a header is usually skipped as mostly syntax
errors (see below).

JavaScript files with a `@flow` comment before their first line of code are read with
Flow's type annotations.

## Files tx0 skips

Some files are left out of a check without a note, because their findings could not be
fixed where they are: copies of other projects (directories such as `vendor`,
`third_party` or `node_modules`), minified and bundled files by their names (`app.min.js`,
`vendor-bundle.js`), and files that say a tool
wrote them, with a comment such as `Code generated ... DO NOT EDIT` or `@generated` at the
top. Language packs add the conventions of their language, such as Go's `testdata`
directories or the output of the TypeScript compiler.

Other files are skipped with a note, in every output format, and checked again by the
next run:

- files larger than 32 MiB;
- files that are not valid UTF-8, or could not be read;
- files whose analysis reached one of its budgets of work, memory or time
  (`TX0_FILE_TIME_LIMIT` sets the time in seconds);
- files that are mostly syntax errors: when more than half of the lines that hold
  anything have a syntax error, the file is taken to be in another language or none, such
  as a log saved with the extension of a script, and no rules run on it. The note gives
  the share of lines. `TX0_UNPARSABLE_PERCENT` sets the threshold (`100` turns this off).
  A file with fewer errors is checked, with a note that its findings may be incomplete;
- minified scripts and style sheets (`.js`, `.mjs`, `.cjs`, `.css`) whatever their names:
  in the first 256 KiB, lines longer than 500 bytes hold at least half of the bytes, and
  fewer than one byte in ten is whitespace. The human and agent formats name up to three
  such files and count the others on one line (`tx0 check FILE` names a file it was asked
  for); JSON and SARIF have one note per file.
