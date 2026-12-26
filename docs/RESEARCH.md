# Research summary

Research is based on current official repository metadata and licenses as of 2026-12-26.

## OpenCode

The official `opencode-ai/opencode` repository is now an archived Go implementation licensed MIT. It demonstrates a terminal-first coding-agent product and provider-agnostic UX. Nirmaan will not copy source or adapt licensing-restricted code; it will independently implement similar capability boundaries.

## Goose

The official `aaif-goose/goose` project is a Rust, extensible AI agent licensed Apache-2.0. It provides useful evidence for provider abstraction and extension-oriented orchestration. Nirmaan remains independently architected and will evaluate compatible interfaces rather than depending on Goose internals.

## Hermes Agent

`NousResearch/hermes-agent` is a current Python agent licensed under MIT. It is a useful reference for growing memory and task tooling, but Python and its runtime model are not used as Nirmaan's core.

## Technology choices

- **Rust** for core CLI, runtime, tools, and provider adapters.
- **clap** for stable CLI parsing.
- **Tokio** for process and asynchronous I/O.
- **ratatui/crossterm** for a portable terminal interface.
- **reqwest/rustls** for provider and web HTTP calls.
- **TOML** for ordinary project and user settings.
- Lightweight file scanning and SQLite/FTS evaluation for context indexing; no required background service.

These choices will be revisited when real provider, UI, and low-resource benchmarks expose constraints.

