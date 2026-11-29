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
| `agent` | no performance, maintainability, style or accessibility packs, and nothing deeper than `project`, so a check after an edit stays short. `tx0 hook` uses it unless `tx0.toml` names a profile |
| `ci` | the tier `recommended` when `tx0.toml` sets none, at every depth |
| `audit` | every security rule at every depth |

Entries of `tx0.toml` win over those of the profile, so a profile can be adjusted line by
line.

## The command line

`--use` takes the same choices as a list, and wins over `tx0.toml`:

```
tx0 check --use security:all,style:off,deep:off
tx0 check --use security/injection:all:deep,reliability/*:recommended:project
tx0 check --use depth:fast
tx0 check --profile audit
tx0 hook --profile none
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
