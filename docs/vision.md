# Vision

## Goal

Build a small, readable, extensible AI agent in Rust whose entire capability set derives from
three world-interaction primitives:

- **read** — acquire information: discover, search, retrieve, inspect
- **write** — change state: create, modify, replace, patch
- **execute** — drive behavior: run commands and processes

Everything else (listing, globbing, grepping, editing, patching, tasks) is a projection or
composition of these primitives. This keeps the kernel auditable and makes the agent's power easy
to reason about.

## Non-goals

- Not a framework with a large plugin runtime.
- Not a general workflow engine.
- Not a proprietary protocol; prefer standard HTTP, SSE, JSON, and JSON Schema.

## Philosophy

1. **Atoms over features.** New behavior should extend an existing interface with an action or
   compose existing actions before introducing a new primitive. The set of primitives is
   intentionally closed.
2. **Commands are projections.** Every model-facing command reduces to one kernel operation; a
   command that cannot do so reveals a missing interface action.
3. **Ports over coupling.** The agent core depends on traits, not on concrete I/O. Adapters are
   replaceable.
4. **Explicit over implicit.** Extension happens through explicit registration at the composition
   root, not through global auto-discovery.
5. **One definition.** Shared types and traits are defined once and reused; adapters convert,
   never duplicate.
6. **Small surface, strong contracts.** Keep public traits object-safe and stable, then extend by
   adding trait implementations instead of modifying the core.

## Inspirations

The agent takes engineering lessons from tools such as opencode and pi: a provider abstraction,
a typed tool protocol, streaming responses, resumable sessions, and permission control. The
implementation deliberately keeps a much smaller core and exposes the same ideas through one set
of traits.
