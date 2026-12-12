# Changelog

Notable changes to tx0 are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## 0.1.4 - 2026-12-12

### Changed

- Cross-file flow findings outside any function or class, such as on a PHP page or at the
  top of a module, no longer share one id between files: their id now includes the code
  they mark. The ids of those findings change once with this release, so suppressions and
  baselines that name them need to be made again. Other findings keep their ids. The cache
  of the cross-file analysis is rebuilt on the first run.

### Fixed

- Long `else if`, `elif`, `elseif` and `ELSIF` chains and SQL `CASE` expressions are checked
  in linear time in every pack. Rules that compared each condition with every earlier one,
  or walked up from every node of a chain nested as deep as it is long, took 3 to 8 s for
  20,000 branches; they now take less than 0.2 s, with the same findings. A TypeScript or
  JavaScript chain of 5,000 branches no longer overflows the stack.
- A TypeScript or JavaScript file with a line longer than 10,000 bytes was taken for a
  bundle and not checked at all; a long line now marks a bundle only when it is as dense as
  minified code. A CSS file is taken for minified only with ten rules on one line, not for
  one long `data:` URL.
- `php:loose-hash-comparison` (default) no longer follows a variable to its assignment when
  the function also binds it by `foreach`, `list()`, `[...] =`, `&`, `global`, `static` or a
  closure's `use`; 0.1.2 was silent on `foreach ($a as $key => $v) { $key == 0 }` after
  `$key = md5($s)`. The redirect and SQL rules of PHP had the same gap.
- `csharp:ignored-string-result` (default) only reports receivers known to be strings: a
  literal, an interpolated string or a variable declared as `string`, not a project's fluent
  extension method such as `cell.PadRight(2)`.
- `php:implicit-nullable-parameter` offers no fix before a required parameter, where
  `?Foo $x = null` is as deprecated as `Foo $x = null`.
- The private-key rules of the secrets pack (default) leave README examples alone whose
  key body is elided with `...`, an ellipsis, `<redacted>` or `[...]`.
- `dockerfile:copy-from-unknown-stage` (default) takes `COPY --from=busybox` and other bare
  names for images. A name is reported when a later stage has it, when it is a stage index,
  or when it is a typo of a stage name, such as `bulid` for `build`.
- `kotlin:exception-not-thrown` (default) leaves functions the file declares alone, such as a
  `@Composable fun NetworkError()`; of names ending in `Error` only JVM and Kotlin errors and
  classes the file declares count.
- `cpp:smart-pointer-array-mismatch` (default) accepts a smart pointer given a deleter, as
  `std::shared_ptr<unsigned char> b(new unsigned char[10], release)`.
- Fixes that broke code: `python:get-with-none-default` fixes only known dicts and mappings,
  not a class whose `get` needs its default; `css:zero-with-unit` keeps the unit in `flex`
  and similar shorthands, where `flex: 1 0` reads the 0 as flex-shrink;
  `cpp:empty-destructor` no longer offers `= default` for the destructor of a union or of a
  class with a union member, where it is deleted; `kotlin:negated-emptiness-check` offers
  `isNotEmpty()` only on strings, collections, maps and arrays of the standard library.
- Fewer false findings: `python:logging-format-mismatch` leaves loguru and structlog loggers
  alone; `go:struct-tag` reports a repeated key only for keys read once through reflect
  (`json`, `xml`, `yaml`, `db`, ...), not go-flags' `choice`; `go:dead-store` sees variables
  given to `new`, which copies them since Go 1.26; `python:mutable-default-argument` skips
  FastAPI endpoint parameters; `python:regex-class-shorthand` reports only bytes patterns
  and patterns with `re.ASCII`; `python:sql-built-from-strings` and
  `python:sql-formatted-before-execution` take names from `secrets.token_hex`, `int`
  parameters and placeholder helpers for fixed parts; `ts:void-discards-value` leaves
  statement and arrow-body `void` alone; `ts:async-describe-callback` leaves suites alone
  in files that import `node:test`; `ts:trailing-undefined-argument` leaves sole arguments, assertions and
  setters alone; `ts:sort-without-comparator` leaves more arrays of strings alone;
  `css:ignored-by-display` leaves replaced elements such as `img` and `input` alone.
- XML files with Django, Jinja, Hugo or ERB tags are no longer checked for well-formedness,
  and the note names them as templates, not as templated YAML.

## 0.1.3 - 2026-12-12

4928 rules: 1082 in `default`, 1779 more in `recommended`, 1408 more in `strict` and 659
more in `all`. This release adds a pack for shell scripts and checks Vue single-file
components, moves rules whose findings on real code were mostly wrong to tier `strict`,
and removes many false findings of the taint rules. Run `tx0 setup` again to update the
section it wrote into AGENTS.md and CLAUDE.md.

### Added

- A pack for shell scripts (`.sh`, `.bash`, and files without an extension whose first
  line runs `sh`, `bash`, `dash`, `ash` or `ksh`; Autoconf `configure` scripts are
  skipped). In tier `recommended`: `shell:remote-script-into-shell` (a download piped into
  a shell, 8 of 8 judged findings real), `shell:eval-of-variable` (25 of 27),
  `shell:unquoted-variable-in-rm` (42 of 42) and `shell:unchecked-cd` (6 of 6); in tier
  `strict`: `shell:errexit-not-set`.
- Vue single-file components: the `<script>` and `<script setup>` blocks of `.vue` files
  are checked as JavaScript or TypeScript, with exact positions for findings,
  suppressions and fixes. New rule `ts:vue-raw-html` (tier `recommended`): `v-html` given
  a value from the address of the page (route query, params, hash or `fullPath`) or a prop.
- 74 new rules from these merges (81 since 0.1.2 with `terraform:password-in-resource`,
  the shell pack and `ts:vue-raw-html`). In tier `recommended`: `go:range-value-field-write`,
  `java:format-conversion-mismatch`, `java:unclosed-jdbc-resource`,
  `java:unclosed-stream-in-chain`, `java:zip-entry-path-traversal`, `php:dump-and-die`,
  `php:test-without-assertion`, `python:assert-true-with-expected` (all 28 judged findings on
  real code were real), `spring:actuator-exposes-all`, `ts:contradictory-range-test` (4 of 4
  real) and `ts:merge-without-prototype-guard` (7 of 8). In tier `all`: `go:context-todo-left`.
  The others are in tier `strict`, most of them without a finding on real code yet; the
  full list is in `docs/rules.md`.
- Go: `go:duration-without-unit` (`context.WithTimeout(ctx, 30)` is 30 nanoseconds),
  `go:copy-into-empty-slice`, `go:index-into-empty-slice`, `go:gin-abort-without-return`,
  `go:echo-debug-mode`, `go:condition-covered-by-earlier`, `go:hardcoded-jwt-key`,
  `go:hardcoded-session-key` (gorilla `sessions.NewCookieStore([]byte("..."))`),
  `go:result-used-with-error-dropped` (`resp, _ := http.Get(url)` followed by `resp.Body`)
  and `go:run-or-flush-error-dropped` (`cmd.Run()`, `cmd.Start()` and `w.Flush()` as
  statements).
- Python: `python:isinstance-joined-types`, `python:main-guard-misspelled`,
  `python:comparison-or-literal`, `python:parametrize-argument-repeated`,
  `python:get-default-mutated`, `python:file-used-after-with`,
  `python:dict-unpacked-as-pairs`, `python:method-tested-as-value`,
  `python:condition-covered-by-earlier`, `python:condition-short-circuited`
  (`if is_safe(target) or True:`), `python:assert-none-on-comparison`,
  `python:jwt-none-algorithm`, `python:django-pickle-sessions`,
  `python:django-field-mutable-default`, `python:image-size-limit-off`
  (`Image.MAX_IMAGE_PIXELS = None`), `python:s3-object-public-acl` (boto3 `put_object(ACL=
  "public-read")` and the bucket and resource calls) and `python:async-client-call-not-awaited`
  (`session.commit()` on an `AsyncSession` or `client.get(url)` on an `httpx.AsyncClient`
  without `await`).
- TypeScript and JavaScript: `ts:inequality-or-always-true`, `ts:loop-index-past-end`,
  `ts:session-cookie-without-secure`, `ts:jwt-decoded-without-verify`,
  `ts:secret-in-public-env-variable`, `ts:redirect-to-page-url-value`,
  `ts:electron-unsafe-web-preferences`, `ts:cors-reflects-origin-with-credentials`,
  `ts:weak-password-hash-cost`, `ts:regexp-from-request`, `ts:password-in-token-payload`,
  `ts:stack-trace-in-response`, `ts:mass-assignment-from-request-body`, and for the
  `images` settings of `next.config`, `ts:next-image-any-host` and
  `ts:next-image-svg-without-csp`.
- Java: `java:compared-with-nan`, `java:float-assertion-without-delta`,
  `java:sample-user-in-code`, `java:jwt-secret-in-code`, `java:jwt-without-verification`,
  `java:request-parameters-populate-bean` (`BeanUtils.populate` with
  `getParameterMap()`), `java:upload-without-limits` (Commons FileUpload without
  `setFileCountMax`, CVE-2023-24998) and the taint rule `java:request-value-evaluated`, with
  sinks in SpEL, EL, OGNL, MVEL, JEXL, Groovy, script engines and Velocity.
  `java:zip-entry-path-traversal` reports a file made from the name of an archive entry
  without a check, as Kotlin, C#, Go and Rust already did; on 27 Java projects it found 2
  findings, both real.
- Kotlin, C# and configuration files: `kotlin:debuggable-release-build`,
  `kotlin:intent-url-in-webview` (a web view that loads an address from the starting
  intent, pack `security/authn-authz`), `csharp:value-task-consumed-twice`,
  `spring:h2-console-enabled` and `spring:stack-trace-in-errors` for Spring Boot
  `application` and `bootstrap` YAML outside development profiles.
- PHP and templates: `php:blade-raw-echo-of-request` (`{!! request('q') !!}`),
  `php:password-compared-as-text`, `php:data-provider-not-static`,
  `php:code-after-test-skipped` (statements after `markTestSkipped`, `markTestIncomplete`
  or `fail`), `html:template-request-value-safe` and `html:template-autoescape-off` for
  Django and Jinja templates, and `html:unescaped-request-value-in-template` for `th:utext`
  and `[( )]` in Thymeleaf.
- The checks of an agent (the hook, `check_changed`, `tx0 check --changed --hints`) add 14
  narrow rules of tier `strict` as hints: `ts:nosql-operator-from-request`,
  `ts:mass-assignment-from-request-body`, `ts:jwt-decoded-without-verify`,
  `ts:redirect-to-page-url-value`, `ts:token-expiry-ignored`,
  `ts:password-in-token-payload`, `ts:cors-reflects-origin-with-credentials`,
  `ts:electron-unsafe-web-preferences`, `python:jwt-none-algorithm`,
  `python:token-expiry-ignored`, `python:django-pickle-sessions`,
  `python:digest-compared-with-equals`, `c:loop-past-array-end` and
  `rust:zip-entry-path-traversal`. In a replay of 2962 ordinary functions they added no
  hint. A rule that `tx0.toml` names keeps its setting, a pack set to `off` in `[packs]`
  keeps its rules off, and `[hook] security-hints = false` turns them off with the rest.

### Changed

- Rules that suggest a feature of a later language version follow the version the project
  declares, and stay silent where it is older:
  - PHP: `require.php` (else `config.platform.php`) of the nearest `composer.json`, for
    `php:legacy-octal-literal`, `php:unused-catch-variable`,
    `php:position-check-for-contains`, `php:missing-property-type` and `php:list-syntax`.
    Without a version they stay silent. On real PHP code 10 819 findings went, none came.
  - Python: `requires-python` of `pyproject.toml`, Poetry's `python` dependency, the target
    version of a formatter or type checker configured there, or `python_requires` in
    `setup.cfg` or `setup.py`, for `python:generic-base-class`,
    `python:typevar-function-signature`, `python:type-alias-annotation` (3.12),
    `python:zip-without-strict` (3.10), `python:compression-module-location` (3.14) and
    `python:pytz-timezone-used` (3.9). Without a version they stay silent. 2383 findings
    went on real code. `python:legacy-union-syntax` and `python:legacy-typing-generic` also
    report in modules with `from __future__ import annotations`, and
    `python:legacy-union-syntax` no longer reports `Optional["X"]` without it, where
    `"X" | None` raises `TypeError`.
  - Java: the release is read from a module's `pom.xml` and the poms above it (properties,
    `pluginManagement`, `${property}`), and in Gradle from `options.release`,
    `sourceCompatibility`, a toolchain, the root build script and convention plugins in
    `buildSrc` or `build-logic`. More rules follow it: `java:instanceof-then-cast` and
    `java:data-class-as-record` (16), `java:concatenated-lines` (15),
    `java:stacked-case-labels` (14), `java:deprecated-without-details` (9),
    `java:anonymous-functional-class`, `java:thread-local-subclass`,
    `java:map-check-then-put` and `java:static-list-sort` (8), `java:diamond`,
    `java:mergeable-catches` and `java:charset-by-name` (7). Without a known release they report as
    before. On 17 Java projects 17 770 findings went and none came.
  - Rust: `rust:map-or-with-bool` suggests `is_some_and` (1.70) and `is_none_or` (1.82)
    only where `rust-version` of `Cargo.toml` (also from the workspace) or the edition
    allows them, and is silent without either.
  - C#: `csharp:check-then-add` and `csharp:single-character-string-argument` suggest
    `TryAdd` and the `char` overloads of `Contains`, `StartsWith` and `EndsWith` only where
    every `TargetFramework` of the project (also from `Directory.Build.props`) has them.
  - JavaScript: the oldest Node of `engines.node` gates the syntax rules (`ts:no-var`,
    `ts:object-shorthand`, `ts:optional-chain-candidate`, `ts:nullish-ternary` and others,
    in JavaScript files only) and the rules that suggest later library functions
    (`ts:has-own-property-call`, `ts:node-builtin-without-protocol` and others, in all
    files). Where a Babel configuration with presets or plugins, a `babel` key in
    `package.json` or `flow-bin` shows a compile step, the syntax rules report as before.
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

- `php:sql-query-from-request`: `query()` and the other SQL sinks on an object the code made
  with `new` of a class that runs no SQL, such as WordPress's `WP_Term_Query` and `WP_Query`
  behind `get_terms` and `get_posts`, or ZoneMinder's `Filter::Query`, no longer take their
  arguments for SQL text. `PDO`, `mysqli` and `SQLite3` objects still do. On 81 PHP projects
  25 findings, all false, are gone.
- `python:request-path-in-file-access`: file objects are no paths. `io.BytesIO` and
  `io.StringIO`, the `file` and the contents of a FastAPI or Starlette `UploadFile`, and
  Django's `request.FILES` (whose names Django cuts to the base name) given to
  `PIL.Image.open` or `zipfile.ZipFile` are no longer reported. The `filename` a client
  gives a Flask or FastAPI upload still is a path.
- TypeScript and JavaScript taint rules: a function without calls that builds a string from
  its parameter, such as `errorUrl(error)` returning `` `${this.settingsUrl}?error=${error}` ``,
  now has a flow record, so input that only reaches the query string of a fixed address is
  no longer reported as a redirect or fetch target. Imports through `tsconfig` `paths` or
  `baseUrl` (`plugins/figma/shared/FigmaUtils`) are not followed yet.
- `shell:errexit-not-set` leaves a script alone that sources another file, which may set
  `-e` for it, and one in which fewer than two commands could fail unhandled: a command that
  is a condition or part of a `&&` or `||` list is handled, and assignments and builtins
  such as `echo`, `exit` or `export` do not count. On 361 projects 465 of 1252 findings are
  gone (moby `hack/validate/*`, linux `scripts/build-version`).
- `rust:needless-question-mark` reports `Ok(x?)` only where `x` calls a function of the
  file, or of `std::fs`, whose error type is written as the function's own: `?` converts
  the error with `From`, so `Ok(x?)` was often needed (4 of 68 judged findings were real).
  `Some(x?)` is reported as before.
- `cpp:manual-mutex-locking` leaves `std::unique_lock` and `std::shared_lock` objects alone:
  they unlock in their destructor only what they still hold (20 of 50 judged findings).
- `ts:code-unit-string-method` leaves code units alone where they are meant: `charCodeAt`
  compared with a number (also after an offset such as `c - 48`), switched over or called on
  a string literal, and `String.fromCharCode` of number literals. Lexers comparing ASCII
  codes were most of the 78 false findings; 892 of 3387 findings on 361 projects are gone.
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
- C: a function that a macro builds by token pasting (`test_read_##EXT`) or that an
  included C file calls counts as used; a variable named in the body of a macro the
  function uses counts as read; a macro used as a statement may expand to `case` labels;
  a `#define` removed by an `#undef` in the same function is local to it; a size factor
  compared with a limit before (`SIZE_MAX / sizeof(T)`) is checked; `strcpy` of a string
  literal is reported only into an array declared too small. On 17 C projects 12 842
  findings went and none came, most of them `c:macro-defined-in-function` (6930) and
  `c:unused-static-function` (4656).
- Python taint rules: `PIL.Image.open` is a file path sink, paramiko
  `SSHClient.exec_command` a command sink, `sqlmodel.text` an SQL sink. The request of an
  aiohttp handler annotated `web.Request`, of Starlette `Request(scope, receive)` and of a
  Pyramid view with `view_config` is input. A `with` statement keeps the type of the
  client it binds, so `async with httpx.AsyncClient() as c` reaches the URL sinks.
- `python:sql-built-from-strings` reports `session.execute(text(f"... '{name}'"))` of
  SQLAlchemy and SQLModel; before, only a rule of tier `strict` did.
- `python:coroutine-not-awaited` covers `asyncio.create_subprocess_exec`,
  `create_subprocess_shell`, `open_unix_connection`, `start_server`, `start_unix_server`,
  `to_thread` and async methods of the file's own classes.
- `python:tls-verify-disabled` reports `verify=False` of boto3 clients and resources,
  `python:weak-key-size` paramiko `RSAKey.generate(1024)` and `DSSKey.generate`, and
  `python:s3-object-public-acl` an ACL held in a constant or set through `BucketAcl` and
  `Object`.
- `python:hardcoded-credential` reads annotated assignments such as `SECRET_KEY: str =
  "..."`.
- `python:undefined-name` leaves names in annotations, in `if TYPE_CHECKING` bodies alone. On real code 25 of 25 judged findings of these kinds
  were false.
- Django migrations are checked now; before, they counted as generated. 12 rules about
  names, docstrings, annotations, unused parameters, nullable text fields and models
  without `__str__` leave them alone, and the header is found anywhere in the file.
  Python files in the fixture directories of linter rules are skipped.
- `python:none-comparison` and `python:bool-literal-comparison` leave comparisons that
  build ORM queries alone, as `select(User).where(User.locked_at != None)`, where `is not
  None` would return every row.
- `python:negated-comparison` is silent inside `__eq__`, `__ne__` and the other comparison
  methods, where its fix recursed forever.
- Go: an import with a major version, such as `github.com/golang-jwt/jwt/v5`, no longer
  hides `true`, `false` and the other predeclared names; `go:tls-verification-disabled` and
  other rules reported nothing in such files (90 to 132 findings on 17 projects).
- `go:index-for-contains` suggests `strings.ContainsRune` for `strings.IndexByte(s, c) >=
  0`, with a fix, and only for a literal below `0x80`; the suggestion `strings.Contains(s,
  0x5f)` did not compile.
- `go:nil-map-write` follows writes in an `if` branch or loop body and map fields of
  structs. `go:cookie-without-protection` checks gorilla `sessions.Options` and leaves
  cookies given to `req.AddCookie` alone. `go:unguarded-field` leaves accesses after a call
  that takes the lock alone (341 to 292 findings), and `go:getter-named-get` names that an
  interface of the file asks for or that would clash with a field (1837 to 1447).
- Rust: `rust:same-lock-taken-twice` and `rust:lock-held-across-await` take `lock()` as a
  lock only where the file names a lock type; an accessor named `lock()` blocked the hook.
  `rust:len-zero-comparison` inside `is_empty` or `len` and
  `rust:cmp-compared-with-ordering` inside `eq`, `cmp` and the other comparison methods no
  longer suggest code that calls the method itself. `rust:token-signature-not-checked`
  knows `insecure_decode` and `insecure_decode_claims` of jsonwebtoken 10, and leaves
  them alone where the function verifies the token with `decode` afterwards.
- `cpp:view-of-temporary-string` counts `str()` only on standard string streams.
- `css:zero-with-unit` leaves custom properties alone: `--inset: 0` makes
  `calc(100% - var(--inset))` invalid.
- `java:string-identity` reports a string literal compared with a method call, as
  `claims.get("role") == "admin"`, outside tests and the JDK's own packages.
  `java:boxed-identity` reports `id == other.id` on fields and getters of a class of the
  same file. Commons FileUpload items (`getName`, `getString`, the stream) are request
  input and `FileItem.write` is a path sink.
- C#: `csharp:sql-from-strings` reads SQL built into a local first
  (`var sql = $"..."; db.Database.SqlQueryRaw<int>(sql)`) and Dapper's `Query` and
  `Execute` methods where input sits in the place of a value (145 to 180 findings on 99
  projects). `csharp:sync-over-async` reports `.Result` in synchronous code, unless the task
  was tested first. Parameters of minimal API route handlers are taint input.
- C#: `csharp:unawaited-async-call` leaves NUnit's `Assert.ThrowsAsync` and `CatchAsync`
  alone (160 false findings on 99 projects), `csharp:test-data-arity` parameters with
  `[Optional]` or `[DefaultParameterValue]`, and `csharp:fact-with-parameters` a `[Fact]`
  that also has `[Theory]` or a data attribute. A generated-code header after a byte order
  mark is recognized, and `*.feature.cs` files are skipped. New fixes for
  `csharp:interpolation-without-holes`, `csharp:rethrow-loses-stack`,
  `csharp:doubled-unary`, `csharp:empty-array-allocation` and
  `csharp:count-instead-of-any`.
- Kotlin: `kotlin:sql-built-from-strings` covers Room's `SimpleSQLiteQuery` and `query`,
  and `kotlin:accept-any-hostname` `setDefaultHostnameVerifier` and the ready-made
  verifiers. `kotlin:global-scope-coroutine` respects an opt-in to the delicate API, and
  `kotlin:static-context-reference` counts only Android classes outside tests. New fixes for
  `kotlin:toast-not-shown`, `kotlin:locale-dependent-case-conversion`,
  `kotlin:pending-intent-without-mutability` and `kotlin:webview-debugging-enabled`.
- PHP request rules know Laravel and Symfony: `$request->q` on a Laravel `Request`,
  `request('q')` and the `Request` facade are input, and a field validated with a limiting
  rule (`in:`, `integer`, `regex:`, `exists:`) is checked. Sinks: `DB::select` and the
  other `DB` methods, Doctrine DBAL and query builder conditions, a string command to
  `Process`, `Http::` calls, `response()->download`, `BinaryFileResponse`,
  `redirect()->to`, `RedirectResponse` and `$request->except(...)` as mass assignment.
- `php:redirect-from-request` and `php:fetch-url-from-request` look at the part of the
  target that decides the site: input after `'/profile/'`, `'?page='`,
  `'https://example.com/'` or `'myapp://open/'` is no longer reported. Input right after a
  value of the code that ends without `/`, `?` or `#`, as `route('index') .
  $request->input('_from')`, still is.
- `php:sql-from-request` takes `exec` as SQL only on a receiver named like a connection or
  with text that starts with an SQL keyword (phpseclib's `$ssh->exec(...)` was reported),
  and `Mail::raw` is no query. `php:unserialize-from-request` leaves calls with
  `allowed_classes` alone. `php:secret-compared-with-equals` knows settings and request
  values by their key (`config('app.admin_token')`, `$request->header('X-Token')`), and
  `php:loose-hash-comparison` follows a variable assigned a hash.
- PHP false findings: `php:missing-parent-constructor-call` reports only where the parent
  with its constructor is declared in the same file; `php:undeclared-property-read`,
  `php:dynamic-property-creation` and `php:undefined-method-on-this` no longer take an
  abstract class as declaring all its members; `php:missing-property-type` leaves
  `$fillable`, `$casts` and the other properties of Laravel's base classes alone;
  `php:hardcoded-ip-address` leaves object identifiers such as `2.5.29.17` alone;
  `php:compound-assignment` no longer suggests `|=`, `&=` or `^=` on an element;
  `php:magic-number` leaves arrays of eight or more numbers alone;
  `php:loop-condition-never-changes` counts a method call on the loop variable as a
  change; the date format rules leave `->format('gif')` alone; `php:dynamic-include` takes
  `base_path('routes/web.php')` as a fixed path; `php:strict-types-not-first` allows a
  shebang line; `php:unconditional-recursion` knows `\chmod()` calls the global function;
  and `php:hardcoded-credential` leaves translation files alone.
- `ts:nosql-operator-from-request` follows request fields held in constants, as
  `const { email } = req.body`.

## 0.1.2 - 2026-12-02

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
