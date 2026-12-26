# Nirmaan

Nirmaan is an experimental, Rust-first terminal coding agent for Linux, macOS, Windows, and Termux. It is designed to provide controlled project assistance through a provider-independent model layer, explicit permissions, and portable tools.

> Status: experimental foundation. The initial release is not feature-complete and must not be described as production-ready.

## Quick start

```bash
cargo run -- --help
cargo run -- doctor
cargo run -- init
cargo run -- config
```

One-shot usage:

```bash
cargo run -- --prompt "Explain this project"
cargo run -- --mode plan --prompt "Plan a refactor"
```

Modes:

- `plan`: read-only planning intent; no changes are executed
- `interactive`: staged work with approval (default)
- `autonomous`: routine authorized actions may continue until a safety boundary is reached

In the terminal interface, press Enter to submit a message, `Ctrl+M` to cycle modes,
and `Esc` or `Ctrl+C` to exit. Provider execution is not available until provider
configuration is implemented.

## Project configuration

`nirmaan init` creates `.nirmaan/config.toml`, `.nirmaan/memory/`, and `.nirmaan/skills/`. Project memory is local and private; do not commit secrets or credentials.

```toml
[model]
provider = "openai-compatible"
model = ""
base_url = "http://localhost:11434/v1"

[search]
provider = "tavily"
```

Set `NIRMAAN_API_KEY` to provide an API key to an OpenAI-compatible endpoint. The key is read only from the process environment and is never written to project configuration.

Web search uses provider credentials from environment variables:

- `TAVILY_API_KEY`
- `FIRECRAWL_API_KEY`
- `BRAVE_SEARCH_API_KEY`

Override the configured provider with `NIRMAAN_SEARCH_PROVIDER`. Use `nirmaan search "query"` or `nirmaan fetch "https://example.com"`.

## Development

```bash
cargo fmt --all -- --check
cargo test
cargo clippy --all-targets --all-features -- -D warnings
```

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md), [ROADMAP.md](ROADMAP.md), [CONTRIBUTING.md](CONTRIBUTING.md), and [SECURITY.md](SECURITY.md).

