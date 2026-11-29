# Security

Please report vulnerabilities privately through GitHub: on the Security tab of the
repository, choose "Report a vulnerability"
([direct link](https://github.com/tx0io/tx0/security/advisories/new)). Please do not open a
public issue. Include the version (`tx0 --version`, and the commit if you built from a
checkout), a description and, if possible, a way to reproduce it. You will get an answer
within a few days.

Fixes go into the latest release. tx0 is before 1.0, so older versions do not get
separate fixes.

The analyzer reads source code that is often not public. Reports about anything that could
send information about analysed code off a machine are especially welcome.

Release archives come with build provenance, which can be checked with
`gh attestation verify <archive> --repo tx0io/tx0`.
