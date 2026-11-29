# Architecture

This document explains how tx0 is put together and why. It describes the intended design as
a whole; the crates that exist today implement its foundation.

## The pipeline

Analysis is a chain of pure functions. Each stage depends only on its inputs, so each result
can be cached under a fingerprint of those inputs and shared between processes, worktrees
and machines.

```
file bytes
  -> tokens and lossless syntax tree       per file
  -> names, scopes, imports                per file
  -> interface                             what other files can see
  -> resolved names and types              per file, reads the interfaces of its imports
  -> control flow and SSA                  per function
  -> summary                               per function, reads the summaries of its callees
  -> findings and fixes                    per file and rule
```

Every arrow is a query in an incremental engine. A query records what it reads. After a
change, a stored result is reused if nothing it read has changed; if it has to run again and
produces an equal value, nothing that depends on it runs (early cutoff). Most edits change a
function body and nothing visible to other functions, so propagation stops at the first step.

## Fingerprints

A fingerprint is a BLAKE3 hash computed in a named domain. Values are hashed through a fixed
encoding: little-endian integers, length-prefixed sequences, tagged variants, and no
collections with unstable order. Different kinds of fingerprints let each stage ignore what
does not concern it:

| Fingerprint | Covers | Lets us skip |
|---|---|---|
| content | the bytes of a file | reading files whose metadata is unchanged |
| syntax | the tree without whitespace and comments | analysis after reformatting |
| interface | exported names, signatures and types | dependents after an edit inside a body |
| summary | what callers can observe of a function | callers after an internal change |
| rule | the code and parameters of one rule | other rules when one rule changes |
| finding | rule, enclosing symbol and normalized snippet | nothing: it keeps a finding's identity when code moves |

Directories are fingerprinted as a Merkle tree, so two trees are compared by descending only
into subtrees that differ.

## Rules across files

Most rules see one file. Rules that need the declarations of other files run in a second
phase. While a file is checked, its language pack also extracts a summary from the same
tree: the types it declares with their supertypes and members, its functions, imports and
exports, and the few uses in bodies that these rules check. A summary is a few flat arrays
of integers and one table of names, with positions kept apart, so its fingerprint changes
only when a declaration changes. Summaries are cached by the content of their file.

The summaries of all files of a language family are merged into a project view: types by
qualified name with resolved supertypes and subtypes, and for module languages resolved
imports, export lists and import cycles. A rule of the second phase records every question
it asks of the view with the fingerprint of the answer, and its findings are reused for as
long as every recorded answer is unchanged. Editing a body checks no other file again;
changing a signature checks the files that read it.

Taint analysis uses the same two phases. In the first, each function body in the shared IR
gets a flow record (crate `taint`): which of its origins (input it reads, its parameters,
results of calls that no library model describes) reach its sinks, the arguments of those
calls and its results, and which kinds of sink each is sanitized for. Records carry no
positions and are stored in the file's summary. In the second, the rules compose the
records of a file with those of the functions its calls resolve to, in any file, and
record each record they read; an edit that does not change what a function does with its
inputs checks no other file again. Sources, sinks, sanitizers and propagators of
libraries are data, in model files of each language pack. A value passed through a call
that nothing describes still counts, but only if it is a part of a request, such as a
field or a parameter a framework filled, and not the request object itself.

## Which rules run on a file

A rule may state what has to be in a file for it to find anything there: nodes of some
kinds, a token with some text, a substring, an import. The rules a configuration selects are
sorted by these triggers once. For each file, one pass over its nodes groups them by kind;
the kinds it holds pick the rules out of that table, and the token texts and imports of the
file are worked out once, only when a picked rule asks for them. A rule that states nothing
runs on every file. A file therefore costs in proportion to the rules that can find
something in it, not to every installed rule. Triggers may only spare work: the rule tests
run every rule with and without them and require the same findings, and `cargo xtask
triggers` proposes triggers from the start of a rule's `check` where it understands all of
it.

## Not reading unchanged files

The file index keeps size, modification and change times, inode and content fingerprint for
every file. A refresh reads only files whose metadata changed. A file written in the same
clock tick as the scan that recorded it is never trusted, because it can change again without
its metadata changing; the scan clock is taken from the file system itself, so it has the
right granularity.

## Watching instead of scanning

Looking at every file costs one `stat` call per file, a few microseconds each, which adds up
to about a tenth of a second for a tree of the size of the Linux kernel. A long-running
process avoids that entirely: it asks the operating system to report changes and updates
only the entries of the paths that changed. A change that touches a directory or an ignore
file, or a report that events were lost, leads to a full refresh. The incremental path is
tested against full refreshes on random histories.

## Caches

Results live in a local store shared by all repositories and worktrees of a user. Objects
are immutable and addressed by fingerprint, so readers and writers need no coordination.
The store is designed to gain further tiers behind it: a team store that only CI writes to
and signs, and a public store of summaries of open-source package versions, with artifacts
encrypted on the client before they leave a machine. Neither exists yet.

## Reproducibility

- No unordered iteration reaches any output.
- Parallel work is merged in a fixed order.
- Every limit is counted in analysis steps, never in time, so results do not depend on load.
- Nothing outside the declared inputs is read: no clock, locale, environment or network.

The test suite checks the central property directly: random sequences of changes are applied
and, after each one, the incremental result is compared with a computation from scratch.

## Packages

Today the language packs and their rules are built into the binary. The plan is to make
languages, rules, library models and presets packages with a manifest, a version and a
fingerprint. Rules from outside this repository would be declarative or run as WebAssembly
in a sandbox that has no access to files, network or clocks and is limited by counted steps.
A rule declares what it reads and the engine enforces it, which is what keeps caching
correct for code we did not write.

## Precision

A rule enters the default set only after its findings on a corpus of real projects, written
by other people, have been reviewed one by one, and every false one has been fixed by
narrowing the rule or by moving it to a later tier. Each rule has tests with code that must
get a finding and similar code that must not, and some are also run on transformed code,
renamed or reformatted, that must get the same findings.

## Unsafe code

The workspace denies `unsafe`. The one exception is `tx0-sys`, which calls the operating
system where the standard library has no interface, such as change notifications. Each call
sits in a small safe function with the reason it is sound, and `cargo xtask policy` fails if
any other crate allows `unsafe`.

## Dependencies

Code from outside the repository is limited to reference implementations of cryptographic
primitives. Everything else, including parsers and the test harness, is written here.
`cargo xtask policy` enforces the list in [dependencies.toml](dependencies.toml).
