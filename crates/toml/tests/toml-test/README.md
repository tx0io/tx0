# toml-test

The TOML 1.0.0 cases of [toml-test](https://github.com/toml-lang/toml-test), the
language-independent test suite for TOML parsers, at commit
`96fd088448ec0f4d9f061c730ed7854399c46faf` (2026-10-27).

The files are those listed in `tests/files-toml-1.0.0` of that commit, copied unchanged:
`valid/` holds documents with the JSON encoding of their values next to them, and `invalid/`
holds documents that a parser must reject. They are used under the MIT license in
[LICENSE](LICENSE).

Some files contain carriage returns, invalid UTF-8 or a byte order mark on purpose, so
`.gitattributes` keeps git from changing any byte of them.
