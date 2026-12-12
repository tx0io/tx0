# Changelog

Notable changes to tx0 are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## Unreleased

### Changed

- Taint rules: two more checks in functions of the project count. The host of a parsed
  URL compared with the host of another, as `host_url.netloc == redirect_url.netloc` in
  Airflow's `get_safe_url`, checks the URL for redirects and fetches, so what such a
  function returns is safe. A `new File(dir, name)` checked by a function of the project, as
  Tomcat's `pathCheck` comparing canonical paths, is checked for the `name` it was built
  from.
- Java taint rules: a call reaches only the methods whose parameter types can take its
  arguments. In nacos, `queryOne(sql, new Object[] {name}, mapper)` on an interface also
  reached an overload `queryOne(JdbcTemplate, String, RowMapper)` of a subtype with the
  same number of parameters, so values bound to `?` were reported as the text of the
  query (`java:sql-query-from-request`).
- `python:sql-query-from-request` and `python:request-value-in-command` move from tier
  `recommended` to `strict`, so the checks of an agent no longer show them as hints. On real
  code 2 of 112 and 1 of 7 judged findings were real: most SQL findings were SQLAlchemy
  statements passed to `execute`, or `execute` methods of objects that run no SQL.
- `python:sql-query-from-request`: a method `execute` or `executemany` of a value of unknown
  type is a sink only when it is given SQL text (built from a constant that reads as SQL, a
  `str`, or a parameter or function result named for SQL). SQLAlchemy statements, as
  `session.execute(build_upsert_stmt(...))` in Airflow, and jobs or commands of other
  libraries are no longer reported.
- `java:hardcoded-credential` moves from tier `recommended` to `strict`: 2 of 18 judged
  findings on real code were real credentials; the others were names, keys of settings or
  sample values.
- `cpp:move-of-forwarding-reference` moves from tier `recommended` to `strict`: 2 of 22
  judged findings on real code were bugs; in the others the parameter was a plain rvalue
  reference or overloads let only rvalues through.
- `ts:callback-this` moves from tier `recommended` to `strict`: 1 of 19 judged findings on
  real code was a bug; jQuery `filter` and `map` set `this` to the element.
- `html:misspelled-attribute` moves from tier `recommended` to `strict`: none of its 21 judged
  findings on real code was a misspelling; most were template syntax (Django, Go, Hugo,
  Polymer) or attributes of a framework directive.
- `c:snprintf-result-accumulated` moves from tier `recommended` to `strict`: 2 of 36 judged
  findings on real code were bugs; most added the result where the buffer was known to be
  large enough.
- `python:request-path-in-file-access` and `python:request-value-in-page` move from tier
  `recommended` to `strict`, so the checks of an agent no longer show them as hints. On real
  code 2 of 27 and 2 of 33 judged findings were real: paths came from the database or
  passed checks in helper functions, and pages were downloads, JSON or autoescaped
  templates. They come back when the analysis knows those checks.
- New rule `terraform:password-in-resource` (tier `recommended`): a database password or a
  Key Vault secret written as a literal in `google_sql_user`, `aws_db_instance`,
  `aws_rds_cluster` and similar resources.
- `c:unchecked-allocation-use` and `c:signal-handler-writes-plain-global` are in tier
  `default` now, so the hook reports them. On 42 C and C++ projects, 55 of 55 judged
  findings of the first and 11 of 12 of the second were real.
- `c:double-free` and `c:use-after-free` are in tier `default` too, as their C++ twins
  already were. They report nothing on those 42 projects, and nothing on 89 pieces of
  correct code that resemble the bugs (a pointer set to `NULL` after `free`, freed on
  separate paths, a `goto` cleanup).
- `c:return-local-address` moves from tier `strict` to `default`, as its C++ twin
  `cpp:return-local-address` already was: a returned address of a local variable is a bug
  in every case the rule reports. It reported nothing on 204 scans of real projects.
- `c:memset-character-zero` moves from tier `recommended` to `strict`. On 14 C and C++
  projects none of its 20 judged findings was a bug: filling a buffer with the character
  `'0'` was meant each time.
- `free-pointer-offset` no longer reports `free(h - 1)`: allocators that keep a header
  before each block give back the start of the block this way.

- A fix is safe when the code does the same after it, in any tier; a fix that may change
  what the code does is unsafe and needs `--unsafe`, `unsafe: true` or a confirmation. Fixes
  that broke code in the test rounds are unsafe or not offered where they would: `append`
  of `String.valueOf(v)` (another overload), `new T[] {...}` dropped for a generic or wider
  array, `public` removed from a test that overrides, and the `is_empty` and `eq` cases in
  Rust.
- A fix that would add syntax errors to its file is no longer shown in the reports of the
  hook and `check_changed` or offered as a code action by `tx0 lsp`; the finding says why. `tx0 fix` and the `fix` tool already
  left such fixes out.
- The section that `tx0 setup` writes into AGENTS.md and CLAUDE.md, and the skill, now say
  `tx0 check --changed --hints --format agent` for the check before finishing. Without
  `--hints` that check left out the hints the hook had just shown. Run `tx0 setup` again to
  update the section.

- `php:redirect-from-request` comes as a hint in the checks of an agent (the hook,
  `check_changed`, `tx0 check --changed --hints`), as the only rule of
  `security/open-redirect` there: 10 of its 11 judged findings on real code were real. The
  other open-redirect rules stay out of the hints; most of their findings were not.
- `ts:unawaited-async-call` and `go:rows-error-unchecked` come as hints in the checks of
  an agent too: a promise of an async call dropped without `await`, and rows or lines read
  in a loop whose ending error is never checked. On real code 26 of 26 and 28 of 30 judged
  findings were real.

### Fixed

- Taint rules, every language: a function of the project that checks its parameter is a
  check for its callers. Where the caller tests the answer, as `if (!isSafeRedirect(u))
  return`, or the function throws when the check fails, as `validatePath(p)`, the value it
  was given is clean for what the function checks (a host against an allow-list,
  `IsAbs`, `startsWith("//")`, a full match of a pattern, a check named for what it checks),
  through any number of files. A value read from a request that is input as a whole, such
  as `req.query.next` in an untyped Express handler, is covered only where a function gets
  it as a parameter. `String.matches` and `re.fullmatch` with a constant pattern count as
  checks.
  A function whose answer is true for an address of another site, as `IsAbsoluteURL(u)`
  returning `u.IsAbs()`, is no check, and neither are two tests where the program goes on
  if either holds and one lets such an address through, as
  `if !IsRelativePath(u) && !IsAbsoluteURL(u) { return }`.
- Redirects to the site itself are no longer open redirects: `new URL(path, base)` with a
  path that starts with a fixed path keeps the host of the base, and the host header,
  `req.hostname`, `req.protocol`, the origin of `new URL(req.url)` or `request.nextUrl` and
  a clone of `request.nextUrl` name this site.
- `sql-query-from-request`: an object or array literal, such as the options of an ORM's
  `query({ where })`, is not the text of a query.
- `python:generator-fixture-without-cleanup` no longer reports a fixture that ends with
  `yield from`: the generator it hands over to may clean up after the test, which `return`
  would skip.
- `ts:async-describe-callback` is silent under Vitest only for the files Vitest runs: those
  that match the `include` patterns of `vitest.config.*`, or its own patterns such as
  `*.test.ts` where the config names none. Mocha specs such as `tests/UI/Login_spec.js` in a
  package whose unit tests run on Vitest are reported again.
- PHP request input checks: data whose `hash_hmac` signature matched the one sent
  (`hash_equals(hash_hmac('sha256', $data, $key), $mac)`, or `!==`, also through a
  variable) is no longer reported as unserialized request input, which blocked the hook;
  a URL whose host resolves to an address that `filter_var(..., FILTER_FLAG_NO_PRIV_RANGE)`
  accepted is no longer reported as fetched; and a redirect target checked with
  `str_starts_with($url, $request->getSchemeAndHttpHost() . '/')` or a path such as
  `'/account/'` is no longer reported. A check with a lone `'/'` still counts for nothing.
- `python:request-value-in-page` no longer takes a file sent with `send_from_directory`
  or `send_file` for HTML built from the request, also inside `make_response`.
- `terraform:password-in-resource` also reads `root_password` of
  `google_sql_database_instance` and `secret_data` of `google_secret_manager_secret_version`,
  and leaves placeholders such as `CHANGE_ME` or `<password>` alone.
- The taint rules take more checks as checks, in every language that has them: membership
  in a map the program holds (Go `if !allowed[host] { return }`, `_, ok := allowed[host]`),
  a value read from such a map (`SORT_COLUMNS.getOrDefault(sort, "created_at")`,
  `TARGETS[to]`), a match of a pattern it holds (`HOSTNAME.matcher(host).matches()`,
  `Pattern.matches("[a-z]+", host)`), data whose HMAC was compared in constant time
  (`hmac.compare_digest(sig, hmac.new(KEY, blob, sha256).hexdigest())`), `isIP(host)`,
  Python's `ipaddress.ip_address(...)` for text other than URLs, and `new URL("/", base)`.
  Values of a number or boolean type, or a list of them, carry no input.
- `java:ignored-caught-exception` reports only where the build is known to compile for
  Java 22 or later, as `_` does not compile before. Most of its findings were in projects
  whose version was set in a parent build file or a toolchain (45 of 52 judged findings
  false).
- `go:bool-literal-comparison` reports only operands known to be a `bool`. Its fix dropped `== true` from a call result of type `any`, such as gitea's `ctx.GetContextValue(k) == true`, and the code no longer compiled. A call result, a field or a dereference is now left alone, and the fix is always safe.
- `tx0 ui`: an empty reason keeps the suppress dialog open, so the text typed next is the reason and not a list of commands. Only Enter confirms a fix or a change of `tx0.toml`; `y` is "copy id" and no longer confirms.
- Taint: a check of the scheme alone is no longer a guard of a URL, the tests inside `a and not b` each count as a check, and a function named for a check whose answer is not tested no longer guards a repeated read elsewhere.
- The taint rules (open redirect, request URL, path and others, every language) take more
  checks as checks: the host, scheme or `netloc` of a parsed URL (`urlparse(u).hostname in
  HOSTS`, `if parsed.netloc:`, `new URL(u).hostname`, `u.Hostname()`, `uri.getHost()`),
  `IsAbs()` and `isAbsolute()`, `startsWith("//")`, membership in a module constant
  (`x not in ALLOWED_HOSTS`, `ALLOWED.has(x)`), the same call repeated after its check
  (`request.args.get("next")`), and project functions named `_allow_redirect` or
  `isSiteUrl`. Input after a fixed start in an f-string (`f"{login_url}?next={x}"`) and
  after `reverse_lazy(...)` no longer counts as choosing where a redirect goes.
- `rust:sql-built-with-format` reports a query built by `let sql = format!(...)` and passed
  as `&sql` or `sql.as_str()`, and `diesel::sql_query(format!(...))`; before, only
  `format!` written in the call was seen. `rust:request-path-in-file-access` sees a value
  that `format!` names in its template, as in `fs::read(format!("/srv/{file}"))`.
- `csharp:sql-from-strings` no longer reports text built from `const` fields and locals,
  from locals assigned once from constant text or a conditional between constants, or a
  value picked from an allow-list (`Allowed.Contains(o) ? o : "Name"`).
- In a tree with C sources and no C++ sources, `.h` headers are checked as C even where the
  text reads as C++, as in vendored single-header libraries (raylib `src/external`): the
  C++ rules no longer report on them.
- `terraform:gcp-gke-network-policy-off` leaves Autopilot clusters alone, and
  `terraform:gcp-kms-rotation-missing` keys whose `purpose` is not `ENCRYPT_DECRYPT`:
  Cloud KMS rotates only symmetric encryption keys.
- `python:optional-field-without-default` is silent in projects that pin Pydantic 1
  (`pydantic<2`, `==1.10.13`, `^1.10`), where an optional field defaults to `None`.
- `rust:constant-assertion` no longer reports `debug_assert!(false)`, which stops only
  debug builds. `go:timer-per-iteration` is silent for Go 1.23 and later, which collects
  timers nothing refers to. `java:test-library-in-main-code` no longer reports a file with
  `@Test` methods. `css:unknown-function` knows Tailwind's `theme()` and `screen()` and the
  `from()`, `to()` and `color-stop()` of `-webkit-gradient()`.
- `python:sql-query-from-request` reports SQL text built with `%` or `str.format` from
  request data again where the session is reached through an imported module
  (`models.db.session.execute("... '%s'" % name)`). 0.1.2 reported only
  `sql-built-from-strings` there, so suppressing that left the flow unreported.
- `ts:async-describe-callback` no longer reports Vitest projects (a file that imports
  `vitest`, or a `package.json` or `vitest.config.*` that names it): Vitest awaits the
  callback.
- `go:header-set-after-write` no longer reports headers set after an informational status
  such as `http.StatusEarlyHints`, or trailers (announced in `Trailer`, `http.TrailerPrefix`).
  `go:status-written-twice` no longer reports the final status after an informational one.
- C functions with a call that passes `true`, `false`, `nullptr` or a compound literal
  (`f(x, true)`, `f((struct v){ 0, 1 })`) are no longer skipped by the flow rules such as
  `c:double-free` and `c:use-after-free`: the parser read those arguments as macro tokens.
- `kotlin:webview-ignores-certificate-errors` no longer reports a `proceed()` that runs in
  a dialog or listener when the same handler is cancelled on the other answer.
- `python:long-line`, `python:whitespace-at-line-end` and `python:unused-import` leave
  Django migrations (`# Generated by Django`) alone again, as in 0.1.1.
- `go:sql-built-from-strings`, `go:rows-not-closed` and `go:rows-error-unchecked` find
  queries on a `*sql.DB` or `*sql.Tx` field that another file of the package declares;
  before, the file itself had to import `database/sql`.
- `cpp:use-after-move` no longer counts `std::move` or a read inside `noexcept(...)`,
  `decltype(...)`, `sizeof`, `static_assert` or a requires expression, nor `&x`.
- PHP request sources: `$this->request`, `request()`, `service('request')`,
  `Yii::$app->request` and `getRequest()`, with the readers of CodeIgniter 4 (`getGet`,
  `getPost`, `getVar`, `getJSON`, ...), CakePHP and PSR-7 (`getQuery`, `getData`,
  `getParsedBody`, ...) and Yii 2 (`getQueryParam`, `getBodyParam`, ...).
- `php:sql-built-by-concatenation` leaves WordPress table names (`{$wpdb->posts}`) and
  properties named like a table or a prefix alone: in WordPress 368 of 487 findings were
  these.
- Python taint rules see a name that a function imports itself, such as
  `from fastapi.responses import FileResponse` inside a handler.
- C# taint rules: a project's own `HttpRequest`, `HttpContext` or `HttpClient` type (a file
  that declares it, or uses an HTTP namespace outside Microsoft and System) is no longer
  request input, and an argument of a known type that is not text is not SQL text for
  `Execute`/`ExecuteAsync`. On Radarr 8 `sql-query-from-request` and 12
  `request-url-fetched` findings, all false, are gone; ASP.NET Core projects are unchanged.
- Playwright's `test.describe(...)` and `test.beforeEach(...)` count as suites and hooks:
  `ts:duplicate-test-title` no longer reports the same title in two `test.describe`
  blocks, and the rules on hooks, focused and skipped tests see them.

## 0.1.2 - 2026-12-01

4847 rules: 1077 in `default` (the same as before), 1774 more in `recommended`, 1338 more
in `strict` and 658 more in `all`. This release fixes what agent sessions on real
repositories ran into: the hook and the final check disagreed, suppressions broke files of
some types, ids of copies could name the wrong file, and some fixes broke the build.

### Added

- Security hints in the checks of an agent: the hook, `check_changed` and
  `tx0 check --changed --hints` add the security packs of tier `recommended` with flow
  analysis, except open redirects, as hints that do not block. `tx0 check`, the gate and CI
  are unchanged. `[hook] security-hints = false` turns them off.
- `[hook] profile` in tx0.toml sets a profile for the hook only; `profile = "none"` is
  accepted.
- Edits made through the shell are checked: `tx0 setup` adds hooks on Bash and
  `run_shell_command` that check the files a command changed (at most 20).
- The hook says when an edit fixed a finding ("fixed 1: ID"), when a file does not parse,
  when tx0.toml cannot be read (exit 0, so the agent learns that nothing was checked), and
  once per session how many findings in uncommitted files predate the session.
- Minified `.js`, `.mjs`, `.cjs` and `.css` files are skipped, with a note.
- Templated YAML files (Helm, Go templates) are named as not checked by the rules that read
  their structure.
- The cache removes trees unused for 30 days, trees of other versions unused for 7 days, and
  temporary files an interrupted write left behind; the default budget follows the free
  disk space. `tx0 cache prune` and `tx0 cache stats`.
- Every line of `--format json` has a `type` (`finding`, `fixed`, `note`).
- 3 rules in `recommended`: `json:duplicate-key`, `python:strip-with-word` and
  `ts:nosql-where-built-from-strings`.

### Changed

- The hook, `check --changed`, `check_changed`, the gate and `explain` use one
  configuration. The `agent` profile no longer turns packs off; it only limits the depth.
  The profiles are ordered: `agent`, none, `ci`, `audit`, each a superset of the one before.
- 17 rules moved to the pack they belong to, among them the ReDoS rules on input to
  `security/denial-of-service` and `ts:nan-equality-test`, `python:length-sign-test` and
  `go:shadowed-assertion-else` to `reliability`. Tiers and levels are unchanged.
- A finding that is also in another file has a 12-symbol id that includes the file; other
  ids are unchanged, and the ids 0.1.1 gave copies still resolve. An id that names several
  copies is refused with their ids and files.
- `tx0 fix --finding ID` applies a fix that may change behaviour only with `--unsafe`, as
  the tool server does. `fix` takes `--tier`, `--profile` and `--use`.
- `tx0 setup` writes files outside the repository only with `--user`, finds every language
  tx0 checks, and writes a workflow with pinned actions, `persist-credentials: false` and a
  timeout. `tx0 init` writes the tier as a comment.
- `check --changed` reports the same findings in every format; the gate counts what `check`
  reports for the project configuration.
- A tool server started again continues the session of the one before (within 12 hours),
  so `check_changed` keeps the edits made before a reconnect.
- The tool server: `check_changed` returns line, column, source line and the fix as a diff;
  `rules` with a path lists only the rules that run there, with filters and paging; `gate`
  lists what fails; `fix` answers `applied: false` with a reason when only unsafe fixes
  exist; `status` names what its last check was made with.

### Fixed

- Suppressions use the comment syntax of the file: `--` in SQL, `/* */` in CSS,
  `<!-- -->` in HTML, XML and Markdown, `{/* */}` between JSX elements, `{{- /* */}}` in
  Helm templates, `{# #}` in Twig, `//` in Prisma and Protocol Buffers, `;` in INI files, and `/* */` in C, so files
  built as C89 still compile.
  Nothing is written into JSON, MDX or files of unknown type; tx0 points to an override in
  tx0.toml instead. Several findings on one line, attributes of a multi-line XML tag, raw
  strings, template literals and multi-line macros can be suppressed.
- The markers `tx0 setup` writes into AGENTS.md and CLAUDE.md are not reported as
  suppressions.
- A suppression of a rule that did not run is not reported as matching no finding.
- Existing flow findings in an edited file are no longer reported as new by the hook and
  `check --changed`.
- Fixes that broke code: `go:empty-interface-spelled-out` and other Go rules follow the Go
  version in go.mod; `rust:bool-literal-comparison` reports only operands that are `bool`;
  `cpp:constant-assignment-condition` does not take a macro before the condition for an
  assignment; the `.empty()` fix is offered only for standard containers; the
  `python:assert-tuple` fix keeps a space after `assert` when the tuple follows it directly.
  `go:ungrouped-parameters` does not join a parameter with a variadic one after it.
  `kotlin:redundant-semicolon` keeps a `;` that is the empty body of a loop or an `if`; the
  fixes of `kotlin:var-could-be-val` and `ts:quoted-member-access` are no longer marked safe.
- A hook answered by the daemon with an option that takes a value, such as `--block low`,
  got no input and reported nothing.
- Fewer false findings: NUnit's `Assert.ThrowsAsync`, `Optional.get()` after AssertJ checks,
  Thymeleaf templates, `if constexpr`, complete `enum class` switches, constant shell, eval
  and SQL strings in Python and TypeScript, Express sending objects, names used only after
  `typeof` in types, exports reached through path aliases, and others.
- `kotlin:unconditional-self-call` no longer reports a call that names a parameter or local of
  the same name, such as a lambda passed in.
- In PHP, a comparison with an empty string or `null` no longer counts as checking input,
  and the temporary path of an upload is not input.
- A gorm handle returned by `GetDB()` from another package reaches the SQL rules.
- `rust:tls-verification-disabled` also finds `tls_danger_accept_invalid_certs` and
  `tls_danger_accept_invalid_hostnames`, the names reqwest 0.13 uses.

## 0.1.1 - 2026-11-30

4844 rules: 1077 in `default` (the same as in 0.1.0), 1771 more in `recommended`, 1338 more
in `strict` and 658 more in `all`. No new rule is in `default`.

### Added

- 185 rules: 36 for PHP, 28 for C#, 28 for Kotlin, 20 for Java, 18 for C++, 18 for Rust,
  17 for C, 13 for JavaScript and TypeScript and 7 for Python. 58 are in `recommended`,
  119 in `strict` and 8 in `all`. They cover buffer ends, string reads, locks and threads in
  C and C++; undefined behaviour of the C++ library; Spring, JPA, JUnit and fields shared
  between threads in Java; unsafe code, FFI, async and processes in Rust; .NET contracts and
  security settings in C#; PHPUnit, WordPress configuration and regular expressions in PHP;
  lateinit, main-thread blocking, lifecycle collection and Android security in Kotlin;
  React effects, password hashes, HMAC comparisons and tokens in JavaScript, TypeScript and
  Python.
- Every file has a budget of work and memory, counted in steps and bytes instead of time,
  so a tree gives the same findings on any machine. A file over its budget is skipped with a
  note in every output format. The second phase, across files, has a budget per view as
  well. `TX0_FILE_BUDGET_LOG` writes what each file used.
- Flow annotations in files with a `@flow` pragma, the lazy imports of Python 3.15, C++
  headers named `.h`, C conditional groups that split one construct, quoted attribute names
  in HCL, and Dockerfile lines that end in two escape characters are read.
- `--help` and `-h` for every command.

### Changed

- Files larger than 32 MiB and files that are mostly syntax errors are skipped, with a note.
- A rule reports at most 10 000 findings per file; a note says how many more there were.
- `--no-cache` stores nothing, also no record of the run.
- Kept reports and daemon sockets are keyed by the build, so an updated binary does not
  serve the findings of the one before.
- The baselines of the TypeScript compiler's test harness are left out.
- macOS uses tx0's allocator, as Linux does.

### Fixed

- Work that grew quadratically or exponentially on some files and trees. In the validation
  corpus, a large C# tree went from 110 s to 15 s at tier `all`, a Rust tree with vendored
  parsers from 130 s to 8 s, and one Python module from 14 s to 0.5 s; the TypeScript
  compiler's tree needs 1.6 GB instead of 5.5 GB.
- A warm run after a check that skipped files reuses the kept report again.
- Lexers, regular expressions, globs, preprocessing, recursion, the input of a hook,
  headers and ignore files are bounded, and input made to exhaust tx0 is tested under a
  memory cap on Linux, macOS and Windows.
- The daemon answers at most 32 requests at once and gives a request 30 s to arrive.
- JSON escapes U+2028, U+2029 and U+0085.
- `check_text` in `tx0 mcp` bounds what it returns, and a fix diffs only the edited lines.
- Rust paths with a turbofish, such as `transmute::<A, B>`, are matched by the rules that
  look for them.
- Uninitialized reads are not reported past a statement that contains a preprocessor
  directive, and a loop body indented with tabs where the loop uses spaces is not taken for
  a deeper one.

## 0.1.0 - 2026-11-29

4659 rules in four tiers: 1077 in `default`, 1713 more in `recommended`, 1219 more in
`strict` and 650 more in `all`. By language: 669 for Java, 549 for JavaScript and
TypeScript, 432 for Python, 356 for C, 273 for C++, 310 for Go, 316 for C#, 287 for PHP,
252 for Kotlin, 215 for Rust, 201 for SQL, 131 for HTML, 83 for CSS, SCSS and Less, 61 for
XML, 211 for Dockerfiles, Kubernetes, Compose, GitHub Actions and Terraform, and 313 for
secrets in any text file.

### Added

- Language packs for C++, SQL (several dialects), HTML, CSS, SCSS, Less and XML, and more
  rules for every other language. Taint analysis for Go, Java, Python, JavaScript and
  TypeScript follows request input across functions and files.
- The tiers follow calibration: a rule is in `default` after its findings on real projects
  have been reviewed.
- `tx0 hook` reports what an agent introduced in its session: findings the edited files did
  not have before the agent's first edit of them, by rule and identity. `tx0 hook --before`
  notes the files before an edit, for clients with a hook there. The report is ranked,
  without duplicates, within a budget of tokens (`--budget`), and gives each finding one
  line of why and its fix as a diff.
- Every rule has a certainty: high, medium or low, from calibration verdicts where there
  are enough, else from its tier. A hook blocks only on high certainty by default
  (`--block`); the rest are hints that do not send the agent back.
- Tools `check_changed` and `rules_for` in `tx0 mcp`; `explain` of a finding is short and
  shows the corrected code, and `fix` applies a safe fix by default.
- `tx0 daemon` keeps the index of a tree in memory and answers check, hook, fix, suppress
  and explain for it. On Linux a hook starts one when none answers, unless `CI` is set or
  `TX0_DAEMON=0`; it ends after ten minutes without requests.
- `cargo xtask bench hook` measures the hook after an edit, with and without a daemon.
- `tx0 setup` finds the languages, git host and CI, coding agents (Claude Code, Codex CLI,
  Cursor, Gemini CLI, GitHub Copilot in VS Code, Cline, Windsurf, Zed, Aider), editors and
  pre-commit tools of a repository and writes their configuration for tx0 after showing the
  plan: tool server and hook entries, a Claude Code skill, a section in AGENTS.md, a GitHub
  Actions workflow or GitLab CI job, a pre-commit entry and editor configuration. Existing
  files are extended in place, a second run changes nothing, and `tx0 setup --undo` takes
  back what it wrote. `tx0` without arguments offers it in a repository that has none.
  `tx0 init --agents` is `tx0 setup` for the coding agents only, with `--client`,
  `--dry-run` and `--user`.
- `tx0 doctor` checks the setup: the binary on `PATH`, the configuration files, the tool
  server, the hook and the cache, with a fix for each problem.
- A Claude Code plugin with the skill, tool server and hook in `packaging/claude-plugin`.
- `cargo xtask rules-audit` checks the metadata, tests and organization of every rule and
  runs in CI. Its findings and what was changed for them are in
  [docs/rules-audit.md](docs/rules-audit.md).
- `docs/rules.md` lists the rules by language, area and tier.
- `cargo xtask bench` has a speed floor for each tier of each pack.
- Commands run in a terminal look for a new version of tx0 once a day and print one line
  when there is one. The request is a plain GET of `https://tx0.io/latest.json`, made in
  the background without any identifier; checks still never leave your machine. Hooks,
  servers, the daemon, machine formats and CI never make it. `update_check = false` in
  `tx0.toml` or `TX0_NO_UPDATE_CHECK=1` turns it off
  ([docs/configuration.md](docs/configuration.md#update-check)).

### Changed

- `tx0 init --agents` writes the configuration instead of printing it. JSON files with
  comments are extended in place.
- 80 rules were renamed so that one concept has one name in every pack, such as
  `long-function`, `too-many-parameters`, `deep-nesting`, `todo-comment` and
  `commented-out-code`. The old names are listed in `xtask/src/audit/organize.rs`.
- Style and metric rules are in the tier `all` now; `recommended` and `strict` keep the
  rules about bugs, weaknesses and smells.
- Rules for Spring, Django, `unittest`, React and Angular find nothing in files that do not
  import the framework.
- A file that cannot be read, or a directory that cannot be listed, is skipped with a note
  in every output format instead of failing the check.
- Findings in `--format json` carry `identity_version`. An identity reads at most the first
  and last 2 KiB of the flagged text, so very long nodes cost the same as short ones.

### Fixed

- Windows: the cache could not lock its files, a removal or rename failed while another
  program held a file, the file watcher could miss the first changes, hooks checked nothing
  because paths and the project root were in different forms, and a directory named with
  non-ASCII letters could crash every command.
- macOS: changes made right after the file watcher started could be missed, so `tx0 mcp`
  could report the findings of a file's old text after its own fix.
- `compile_commands.json` written for MSVC: commands are split as Windows splits them, and
  `cl` and `clang-cl` options (`/I`, `/D`, `/U`, `/external:I`, `/FI`, `/std:`) are read.
- Memory of `tx0 lsp` levels off over long sessions instead of growing.
- Some C, C++, SQL, C#, Kotlin and Rust rules took time quadratic in the length of long
  expression chains, and the null analysis behind the across-calls rules could need
  exponential memory on blocks with many calls that may return nothing.
- The cache recovers damaged segments without losing records and keeps to its budget after
  an interrupted collection.
- PHP: code that PHP itself rejects is reported as a syntax error.

## 0.1.0-alpha.3 - 2026-11-28

The first release built for every supported system. It has 1183 rules in four tiers: 353 in
`default`, 401 more in `recommended`, 426 more in `strict` and 3 more in `all`. By language:
199 for Go, 230 for Python, 259 for JavaScript and TypeScript, 363 for Java and 132 for C.

### Added

- Builds for Linux on x86_64 and aarch64 (linked statically), macOS on x86_64 and Apple
  silicon, and Windows on x86_64 and ARM64. Every archive is tested on its own system before
  it is published, and the wheels on PyPI and the npm packages cover the same systems.
- 563 rules since 0.1.0-alpha.2, most of them for Python, Java, Go, JavaScript and
  TypeScript: bugs that one file shows, security problems, regular expressions, library
  misuse, naming, metrics and code smells. Rules can read facts from project files such as
  `go.mod`.
- `tx0 metrics` reports lines, comments, complexity, nesting, length and parameters of files
  and functions, and the code that is duplicated across the tree.
- `tx0 coverage` reads line coverage from lcov, Cobertura and JaCoCo reports.
- `tx0 gate` evaluates the conditions of `[gate]` in `tx0.toml` on new code and on the
  whole tree: findings, duplication, complexity and coverage.
- A GitHub Action in this repository that runs `tx0 check`, keeps the cache between runs and
  uploads the findings to code scanning.
- In `tx0 ui`, actions are labelled buttons and clickable filter chips, a palette lists
  every action by name, and the selected finding is explained in plain words. It rereads
  `tx0.toml` and the baseline when they change, and where files cannot be watched it polls
  every 2 seconds and says so.

### Changed

- `--since` and `--changed` check only the files that changed, instead of checking the whole
  tree and filtering the findings afterwards.
- The static Linux builds use a thread-caching memory allocator of their own in place of
  musl's.
- Release archives are built with fat LTO and without debug information and, on Linux and
  macOS, with profile-guided optimization.
- The npm launcher replaces its Node process with tx0 where Node allows it (22.15 and later,
  not on Windows), so `tx0 lsp` and `tx0 mcp` run as one process.
- `install.sh` and `install.ps1` download the archive and its checksum in one batch.

### Fixed

- `tx0 fix` and `tx0 suppress` write only over the text their edits were computed from, and
  a fix that would add a syntax error is refused.
- A rule that panics is reported as a finding, and the other rules still run.
- The `fix` tool of `tx0 mcp` requires finding ids. Check paths that name nothing are
  rejected, and `tx0 mcp` finds the root of the tree as the other commands do.
- Each analysis is stored under the fingerprint of the bytes it was made from, so a file
  that changes during a check cannot leave a wrong result in the cache. The index and the
  record of the last run are saved through temporary files of their own.
- tx0 keeps working when the cache directory or `.git` cannot be written.
- Long operator chains in C and Python no longer exhaust the stack, and the search for
  duplicated code stays linear on code that repeats itself.
- On Windows, file URIs with drive letters are read correctly by the language server, and
  SARIF artifact paths are percent-encoded. On macOS, file names that are not UTF-8 are
  skipped.

## 0.1.0-alpha.2 - 2026-11-27

The same code as 0.1.0-alpha.1, for Linux on x86_64 only, published in more places.

### Added

- The npm package `@tx0/cli` with the Linux x86_64 binary; `npx @tx0/cli check` runs it.
- `install.sh` and `install.ps1` on tx0.io, which check the SHA-256 sum of the archive
  before installing it.

## 0.1.0-alpha.1 - 2026-11-27

The first preview: a static Linux x86_64 binary and a wheel on PyPI (`pip install tx0`). It
has 620 rules: 121 for Go, 18 for Python, 134 for JavaScript and TypeScript, 215 for Java
and 132 for C.

### Added

- Language packs for Go, Python, JavaScript, TypeScript (with JSX), Java, C, C++, PHP, Rust,
  C# and Kotlin, each with its own lexer and parser, name resolution and rules. The C pack
  includes a preprocessor that maps expanded tokens back to the source. `.h` headers go to
  the C or the C++ pack, whichever has more files of its own in the tree.
- Rules in four tiers, `default`, `recommended`, `strict` and `all`, listed in
  [docs/rules.md](docs/rules.md), which is generated from the rules.
- A shared syntax tree, control flow graphs in SSA form and dataflow analyses (constants,
  liveness, definite assignment, nullness, function summaries) for all languages.
- `tx0 check` with human, agent, JSON and SARIF output; `--changed`, `--since`, `--new` with
  a baseline from `tx0 baseline`, and `--delta`; filters by level and tier; a gate in
  `tx0.toml`; exit codes 0 to 3.
- Short finding ids that stay the same when unrelated code changes, used by `tx0 explain`,
  `tx0 fix --finding` and `tx0 suppress`.
- `tx0 fix` for fixes that keep behaviour, with `--unsafe`, `--dry-run` and `--diff`.
- `tx0 ui`, a terminal interface built on ratatui and crossterm. It opens on an overview of
  the findings by area (security, reliability, maintainability, performance) and level,
  with new and fixable counts and the top rules and files, and goes down to a rule, a file
  and a finding shown in its code with syntax colors, the message under the line and the
  fix as a diff; Esc goes back and the crumbs show where you are. A hint bar lists the keys
  of each view, `:` takes commands with completion, `/` filters lists as you type, `g`
  opens a which-key popup, and `?` lists every key. Fixes, suppressions with a reason,
  `$EDITOR`, and turning a rule off for a file, a directory or the project are one key or
  one menu away. Lists of a hundred thousand findings stay within a frame: only visible
  rows are drawn and long filters run in slices between frames. It follows saves, rereads
  `tx0.toml` and the baseline when they change, marks new findings, and polls every
  2 seconds where files cannot be watched. Colors adapt to dark and light terminals, 256
  and 16 colors and `NO_COLOR`, with ASCII lines where the locale is not UTF-8.
- A settings view in `tx0 ui` with every setting of `tx0.toml`, its value, where it comes
  from and what it does, and a searchable catalogue of rules with levels and parameters.
  Changes show as a diff, are checked with the configuration reader, and are written in
  place with `tx0_config::edit`, which keeps comments and formatting.
- Quality areas for rules, derived from their tags: security, then performance, then
  reliability for bugs, concurrency and resources, and maintainability for the rest.
- Output for terminals: `tx0 check`, `tx0 fix` and `tx0 baseline` show a line of progress
  on standard error, and reports group findings by file, in color, with fixes as the lines
  they change, hyperlinks to files and a summary with counts by level and area. Pipes, CI
  and `TERM=dumb` keep the plain output, and machine formats never change. `NO_COLOR`,
  `CLICOLOR_FORCE` and `--color` are followed.
- `tx0 watch` checks the files that change and, in a terminal, logs the findings that came
  and went, with keys to check again, fix, open the editor and switch to `tx0 ui`;
  `--live` shows all findings on the whole screen.
- Suppression comments that need a reason and can expire; expired and unused suppressions
  are reported.
- `tx0.toml` with tiers, excludes, rule levels, overrides by path and a gate. Mistakes are
  reported by line, with the likely meant name for typos. `tx0 init` writes a commented
  file.
- `tx0 lsp`, a language server that checks the editor's buffer as you type and offers fixes
  as quick fixes.
- `tx0 mcp`, a Model Context Protocol server with the tools `check`, `check_text`, `fix`,
  `explain`, `suppress`, `rules` and `status`.
- `tx0 hook` for the post-edit hooks of coding agents, and `tx0 init --agents` with
  configuration for several clients and a section for AGENTS.md.
- `tx0 rules` and `tx0 explain` to list the rules and say why one runs on a file.
- `tx0 status`, `tx0 tree`, `tx0 diff` and `tx0 watch` (Linux for now) for the file index.
- An incremental engine with early cutoff, BLAKE3 fingerprints in named domains,
  content-addressed stores and a file index that reads only changed files.
- Byte-identical output for the same inputs, with any number of threads; incremental
  results are tested against computations from scratch on random histories.
