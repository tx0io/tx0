# tx0 for Claude Code

A Claude Code plugin with the tx0 skill, the tool server (`tx0 mcp`) and the hooks before
and after edits (`tx0 hook --before`, `tx0 hook`). It is the same configuration `tx0 setup`
writes into a repository. The files are generated from `crates/cli/src/clients.rs`; a test
keeps them in step.

```
/plugin marketplace add ./packaging/claude-plugin
/plugin install tx0@tx0
```

The plugin expects `tx0` on `PATH`. See [docs/setup.md](../../docs/setup.md).
