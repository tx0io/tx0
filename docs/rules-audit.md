# Rules audit

`cargo xtask rules-audit` checks every rule of every pack and fails when one falls short.
CI runs it with the other repository checks, and the workspace tests run it too. The
table below is written by `cargo xtask rules-audit --write`; the audit fails when it is
out of date.

## What is checked

**Metadata.** The id is `tx0/<pack>:` and lowercase words joined by single hyphens. The
summary is one sentence in the project's own words: no final period, no dash, no names of
other analyzers, and not an order. The tags come from a fixed list, and at least one says
what kind of problem the rule finds. The area (security, reliability, performance or
maintainability) is derived from the tags in one place, `tx0_config::Area`, and must be
plausible: a security rule names the weakness with a `cwe-` tag, and a rule that speaks of
passwords, ciphers or injection is a security rule. The documentation of the rule's type
says what it finds and why that matters. A rule that offers fixes declares their
applicability, and its tests expect each kind it declares.

**Tests.** Every rule has an example with a line it must report and code it must leave
alone, and the example runs through the variants that keep the meaning of the code
(declarations before, spaces around operators, comment lines, blank lines and the like).
A few rules cannot be shown by an annotated example of one file, for instance because the
annotation would change what is found; the audit lists them with the reason, and they
still need a test. Every rule with a fix has a test that applies it, and the shared helper
checks the round trip: the fixed text parses as well as before, and the rule offers no
fix on it any more. The audit also applies the fixes to the examples itself. All rules
of a pack run on long operator chains and deep nesting on a small stack, in linear time
(`crates/cli/tests/deep_input.rs`, measured in optimized builds), and on damaged and
random input without a panic (`crates/cli/tests/rules_on_damaged_input.rs`).

**Organization.** No two rules of a pack have names that differ only in plural or word
order, summaries that share most words, or the same findings with the same messages on
the examples of the pack. A concept that several packs have carries the same name in
each; the table of names is in `xtask/src/audit/organize.rs`. Style and metric rules are
in the tier `all`, and rules that find bugs or weaknesses never are. A rule for a framework
finds nothing in a file that does not import it. `docs/rules.md` lists the rules by
language, area and tier.

**Cost.** `cargo xtask bench` measures what each rule costs on the sample files, and no
rule may take more than a tenth of its language's analysis. Each tier of each pack has a
floor for the speed of the whole analysis.

## Counts

<!-- counts: written by `cargo xtask rules-audit --write` -->

| Pack | Rules | Areas (sec / rel / maint / perf) | Tiers (def / rec / strict / all) | With fixes | metadata | tests | organization | examples |
|---|---:|---|---|---:|---:|---:|---:|---:|
| Go | 322 | 61 / 154 / 96 / 11 | 86 / 103 / 81 / 52 | 38 | 44 | 24 | 2 | 0 |
| Python | 458 | 79 / 193 / 165 / 21 | 93 / 139 / 123 / 103 | 24 | 35 | 15 | 7 | 0 |
| JavaScript and TypeScript | 581 | 93 / 223 / 257 / 8 | 102 / 211 / 121 / 147 | 56 | 34 | 26 | 15 | 0 |
| Java | 701 | 82 / 262 / 314 / 43 | 111 / 226 / 283 / 81 | 59 | 138 | 37 | 10 | 0 |
| C | 373 | 44 / 183 / 142 / 4 | 72 / 107 / 152 / 42 | 13 | 51 | 17 | 2 | 0 |
| Kotlin | 282 | 49 / 106 / 105 / 22 | 38 / 114 / 102 / 28 | 28 | 61 | 35 | 12 | 0 |
| PHP | 329 | 97 / 111 / 111 / 10 | 99 / 99 / 58 / 73 | 29 | 18 | 61 | 46 | 0 |
| Rust | 233 | 31 / 62 / 113 / 27 | 35 / 64 / 77 / 57 | 11 | 82 | 38 | 16 | 1 |
| C# | 345 | 61 / 147 / 100 / 37 | 66 / 146 / 94 / 39 | 6 | 43 | 16 | 24 | 0 |
| C++ | 291 | 25 / 164 / 87 / 15 | 92 / 86 / 76 / 37 | 27 | 8 | 40 | 50 | 0 |
| SQL | 201 | 14 / 108 / 59 / 20 | 49 / 63 / 89 / 0 | 2 | 38 | 47 | 34 | 0 |
| Shell | 5 | 2 / 2 / 1 / 0 | 0 / 4 / 1 / 0 | 0 | 0 | 0 | 0 | 0 |
| Secrets | 313 | 313 / 0 / 0 / 0 | 141 / 166 / 6 / 0 | 0 | 1 | 0 | 1 | 0 |

<!-- end of counts -->

The columns after "With fixes" count the problems the audit finds, by group. A pack whose
count is zero is strict: a rule of it that falls short fails CI. The packs are made strict
one at a time, in `STRICT` in `xtask/src/audit/mod.rs`; until then the audit lists their
problems without failing. Many rules were added to every pack after the first audit, so
the five packs it first fixed are listed again.

## What the first audit found and fixed

The first run found 612 problems in 1277 rules. They were fixed as follows.

- **Names.** 80 rules were renamed so that one concept has one name in every pack. Metrics
  follow one scheme: `long-` for a length, `too-many-` for a count, `deep-nesting` for a
  depth and `-complexity` for a computed measure, so `function-length`, `long-method` and
  `long-function-body` are now `long-function` everywhere, and `parameter-count`,
  `long-parameter-list` and `too-many-parameters` are `too-many-parameters`. Other
  concepts were aligned the same way, among them `commented-out-code`, `todo-comment`,
  `hardcoded-credential`, `predictable-secret`, `sql-built-from-strings`, `finally-jump`,
  `format-arguments`, `nested-switch`, `identical-functions`, `bool-literal-comparison`
  and the `*-naming` rules of Python. `cognitive-complexity` became
  `nesting-weighted-complexity`, the name the other packs already used. The TypeScript
  rule `self-comparison`, which is about the NaN idiom, became `self-comparison-for-nan`
  so it is not mistaken for `identical-operands`. Source files, types and tests were
  renamed with the rules.
- **Tiers.** 299 style and metric rules moved from `recommended` or `strict` to `all`.
- **Metadata.** Security rules without a weakness got a `cwe-` tag (`gets`, the
  `strncat` and `strncpy` limits, hard-coded IP addresses, `locals()` in Django
  templates). Four Python reliability rules at level `note` are now warnings, and the
  summaries of hard-coded IP addresses read the same in every pack. Five rules got
  documentation that says why the finding matters.
- **Framework rules.** Four Spring rules, four Django rules, the `unittest` alias rule,
  two React rules and the Angular sanitizer rule now check the imports of the file first.
  `django-debug-setting` and `react-raw-html` are left ungated, with the reason in the
  audit.
- **Tests.** About 60 rules got examples that run through the variants, among them every
  metric rule, with low limits set through the new `Setup` of `tx0_rule::testing`, and
  rules that depend on the file name, such as header rules in C. Two C rules had no test
  at all. About 30 examples got code the rule must leave alone. 15 rules got a test of
  their fix, and about 30 fix tests now assert the applicability they used to drop. The
  fix helpers of all packs go through `tx0_rule::testing::fixed`, which checks the round
  trip.
- **Deep and damaged input.** The chain tests cover more operators and nesting, and
  measure growth in optimized builds; a new test runs every rule on damaged and random
  input.

## The default tier

A second pass looked only at the rules of the tier `default`, which run without any
configuration. Such a rule finds a bug or a security problem (tag `bug` or `security`), its
precision on the corpus of `docs/calibration` has a lower bound of at least 90 %, or all of
its findings there were judged true, and no single project holds most of them.

- **Tiers.** 15 rules left default for the policy of the calibration: five whose findings
  come mostly from one project, and ten that find smells rather than defects. The packs
  without a corpus in the calibration (C++, C#, CSS, Kotlin, PHP and SQL) were run at tier
  default on the trees of their benchmark corpora, and up to eight findings per rule were
  judged. 32 rules with false findings moved to recommended; the commit lists the cause of
  each. Rules whose other verdicts are only fixtures, generated files or tests outside test
  directories stayed.
- **Fixes of rules.** `cpp:uninitialized-read` counts `T x{...}` and `T x(...)` as
  initialized. Four rules for a framework (Spring Security, Mockito, Flask and React) check
  the imports of the file first.
- **Metadata and tests.** Ten security rules got the CWE of what they find, six summaries
  and twelve documentation comments were rewritten, and about twenty default rules got
  code their examples must leave alone, variants, or a test of their fix. The audit now
  reads the `rule!` declarations of the PHP pack.

What remains for the default tier are six concepts that carry different names across
packs, such as `nan-comparison` and `nan-equality`, and the packs above need a corpus of
their own in `docs/calibration` to measure their default rules the same way as the others.
