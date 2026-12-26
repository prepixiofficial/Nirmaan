# Copilot repository instructions

- Preserve the Rust-first modular architecture in `docs/ARCHITECTURE.md`.
- Use `anyhow`/typed errors at internal boundaries consistently and avoid panics in runtime paths.
- Write focused tests for tool boundaries, permissions, configuration, and provider behavior.
- Keep project memory and credentials separate; never add secret examples or plaintext credential fallback.
- Before remote repository, push, merge, release, or settings operations, explain consequences and require approval.
- Run targeted tests before broad tests, and keep `main` buildable.

