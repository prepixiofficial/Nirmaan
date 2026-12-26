# Agent instructions

- Keep changes small, modular, and independently testable.
- Primary language: Rust. No additional runtime without a documented reason.
- Do not store API keys or tokens in source, configuration, logs, or project memory.
- Keep all file operations inside the authorized workspace unless explicitly broader.
- Classify destructive, privileged, network-sensitive, and irreversible operations.
- Never silently weaken tests or hide failures.
- Use `cargo fmt --all`, `cargo test`, and `cargo clippy --all-targets --all-features -- -D warnings`.
- Update README, architecture, roadmap, and status after behavior changes.
- Do not claim a cross-platform or Android build works unless it was actually built and, where stated, tested.

