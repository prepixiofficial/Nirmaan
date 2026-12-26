# Architecture

Nirmaan is a modular application, not a collection of services.

```text
CLI / presentation
  -> Agent runtime
     -> Model provider interface
     -> Tool registry
        -> File/process/platform adapters
     -> Permission manager
     -> Context and memory
  -> Configuration and credentials
  -> Skills and web/Git integrations
```

## Boundaries

- **CLI/TUI** handles input, rendering, cancellation, and approval presentation.
- **Runtime** owns task state and the primary agent loop.
- **Providers** implement a common streaming request interface.
- **Tools** expose validated, structured operations and never own provider logic.
- **Permissions** enforce workspace and action policies outside tool implementations.
- **Context** ranks project content and summaries within a token budget.
- **Memory** is project-local and separate from credentials and conversation history.

## Safety

The application will not claim to provide a sandbox merely through process isolation. Workspace containment, secret redaction, command classification, and explicit approval are required, while OS-level isolation remains an optional platform capability.

