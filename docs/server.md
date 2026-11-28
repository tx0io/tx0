# Pushing to a tx0 server

A tx0 server keeps the reports of a team's checks: the findings of each branch and pull
request, their history, and the review of findings in a web console. Analysis stays where
it is. `tx0` runs the check and sends the server a report of what it found.

## Logging in

```sh
tx0 login https://app.tx0.io
```

This is the device login of RFC 8628. `tx0` prints an address and a code, opens the
address in the browser (`--no-browser` leaves that out), and waits until the code is
approved there. The token is kept in the system keychain when its command line tool works
(`secret-tool` on Linux, `security` on macOS, the credential vault through PowerShell on
Windows), otherwise in `credentials` in the configuration directory, readable only by you.
`TX0_CONFIG_DIR` moves that directory, and `TX0_CREDENTIALS=file` keeps tokens in the file.

`tx0 whoami` shows the account of the token. `tx0 logout` revokes the token on the server
and forgets it.

## Configuration

```toml
[server]
url = "https://app.tx0.io"
project = "acme/payments"     # org/name on the server
snippets = "none"             # none (default), context or full_file
security_snippets = false     # excerpts of security findings too
```

The server is `TX0_SERVER`, else `url` above, else the server of the last login. The token
is `TX0_TOKEN`, else the stored one. `--project` overrides `project`. Plain `http://` is
accepted only for this machine. Certificates are checked against the Mozilla roots;
`TX0_CA_FILE` (or `SSL_CERT_FILE`) adds the certificates of a PEM file, and `HTTPS_PROXY`
and `NO_PROXY` are followed.

## What a push sends

`tx0 push` sends the findings of the last `tx0 check` when they are those of the tree as it
is now; otherwise it checks the tree first. `tx0 check --push` checks and then pushes.
Either way the report covers the whole tree, also after a check of some paths or with
`--since`.

A report is version 1 of `application/vnd.tx0.report+json`. It carries:

- the findings, as `tx0 check --format json` writes them: rule, level, path, range,
  message, identity, notes and the fix;
- the tool version and a digest of `tx0.toml`, the root fingerprint and file count of the
  tree;
- git: commit, parents, branch, the pull request (from the variables of GitHub Actions,
  GitLab CI, Bitbucket Pipelines and Azure Pipelines), the remote URL without credentials,
  whether there are uncommitted changes, the merge base with the target branch and the files
  changed since;
- the rules that have findings, counts by level, the result of `[gate]` when there is one,
  and totals of `tx0 metrics`.

Before it builds a report, `tx0` asks the server for the analysis it holds for the branch
and for its snippet policy. When this machine pushed that analysis, the report is a delta:
the findings added, removed and moved since, and a digest of the whole set, which the server
compares with its own. Otherwise it is a snapshot. A refused delta is sent again as a
snapshot.

Reports are signed in `Tx0-Signature` with HMAC-SHA256, the key derived from the token.
A CI token registered with an Ed25519 public key signs with the private key from
`TX0_SIGNING_KEY` (32 bytes, base64).

## Source code

None by default. Excerpts are sent only when the server's policy (the lower of the
organization's and the project's) and `snippets` in `tx0.toml` both allow them, at the lower
of the two levels. Excerpts of security findings need `security_snippets` on both sides.
Secret values in excerpts are blanked: private key blocks, tokens of well-known services,
passwords in URLs, and string literals assigned to names such as `password` or `api_key`.

`tx0 push --dry-run` prints the policy in force, the counts, the size, every excerpt with its
file and lines, and the report itself, and sends nothing.

## CI

```yaml
- uses: tx0io/tx0@main
  with:
    server-url: https://app.tx0.io
    server-token: ${{ secrets.TX0_TOKEN }}
```

The action pushes after the check when both are set. Elsewhere, set `TX0_SERVER` and
`TX0_TOKEN` and run `tx0 check --push`.

## Agents

When a server, a project and a token are configured, `tx0 mcp` adds the read-only tool
`server_status`: the last pushed analysis of the current branch, its findings by level and
area, and its gate.
